//! The branch a task started from by name is gone at origin: merged there, or named anew by you (base_gone/landed.rs
//! finds which), the task moves to the branch it went to, with its own commits alone, and its pull request with it. The
//! base (`from`), the start (`baseSha`) and the reviewed commit change in the one write that keeps the sync
//! (`patch`), so a move that stopped half-way is simply looked at again. Not merged, you are asked once (`ask`).
pub mod landed;
use super::{fetch_main, fetched_at, Synced};
use crate::flow::git::{dirty, gh, head_of};
use crate::flow::task::h;
use crate::json::*;
use crate::store::fetch;
use crate::store::repos::{branch_of, git_full, git_out};
use crate::store::settings::from::named;
use crate::store::tasks::Task;
use landed::{landed, last_copy, Landed};
use std::collections::HashSet;
use std::path::Path;

/// How long the rebase of a task's own commits may take.
const REBASE_MS: u64 = 300_000;
/// How many merged bases in a row are followed.
const HOPS: usize = 10;

/// A move from one base to the next. `start`: the last commit of the old base on the task's branch, what its own commits
/// come after. `pr`: the merged pull request ("" when it is not known, or you named the branch yourself: `said`).
/// `rebased`: its commits were written anew; `merges`: some of them were merges, which a rebase drops. `closed`: the
/// task's own pull request went with its base.
#[derive(Clone, Debug, Default)]
pub struct Moved { pub from: String, pub to: String, pub pr: String, pub said: bool, pub start: String, pub rebased: bool, pub merges: bool, pub closed: bool }

fn lines(text: &str) -> HashSet<String> { text.lines().map(str::to_string).filter(|l| !l.is_empty()).collect() }
fn holds(tree: &Path, commit: &str, tip: &str) -> bool { git_out(tree, &["merge-base", "--is-ancestor", commit, tip]).is_ok() }
/// The base's commit the task took last.
fn taken(t: &Obj) -> &str { [t.s("syncedTo"), t.s("baseSha")].into_iter().find(|s| !s.is_empty()).unwrap_or("") }

/// The branch you named for this task instead of `b` (`workspace.from` on the task itself), unless origin did not have
/// that one either when you were asked last.
fn answer(root: &Path, t: &Obj, b: &str) -> Option<String> {
    let own = t.at("settings").s("workspace.from");
    let to = if own == "main" { super::default_branch(root) } else { named(own)?.to_string() };
    (to != b && t.at("syncBlocked").at("ask").s("was") != own).then_some(to)
}
/// Held with the question which branch to use, and not answered yet: nothing is tried until it is.
pub fn unanswered(root: &Path, t: &Obj) -> bool { asked(t) && answer(root, t, &super::main_branch(root, t)).is_none() }
fn asked(t: &Obj) -> bool { t.at("syncBlocked").b("ask") }
fn ask(t: &Obj, b: &str, at: &str, why: &str) -> Synced {
    Synced { status: "error", hold: fetch::which_branch(b, at, why, t.s("id")), ask: Some(json!({ "branch": b, "was": t.at("settings").s("workspace.from") })), ..Default::default() }
}

/// Where the work of the gone branch `b` is now: the commit and the name of a branch origin has, and the move there.
/// Else what the sync ends with: the question, or a fetch that failed.
pub fn follow(root: &Path, t: &Obj, tree: &Path, b: &str) -> Result<(String, String, Moved), Synced> {
    let mut m = Moved { from: b.into(), ..Default::default() };
    let mut seen = vec![b.to_string()];
    let mut known = taken(t).to_string();
    let mut hop = answer(root, t, b).map(|into| Landed { into, head: last_copy(tree, b, &known), ..Default::default() });
    m.said = hop.is_some();
    loop {
        let at = seen.last().cloned().unwrap_or_default();
        let l = match hop.take() { Some(l) => l, None => landed(root, t, tree, &at, &known).map_err(|why| ask(t, b, &at, &why))? };
        // The newest of the bases' commits on the branch: its own work comes after it.
        let s = git_out(tree, &["merge-base", "HEAD", &l.head]).unwrap_or_default();
        if m.start.is_empty() || (!s.is_empty() && holds(tree, &m.start, &s)) { m.start = s; }
        if m.pr.is_empty() { m.pr = l.pr; }
        if m.start.is_empty() || seen.contains(&l.into) || seen.len() > HOPS { return Err(ask(t, b, &at, "where its work went could not be followed")); }
        let fetched = fetch_main(tree, &l.into);
        if fetched.as_ref().is_err_and(|e| fetch::no_such_branch(&e.msg)) {
            if m.said { return Err(ask(t, b, b, &format!("{} is not at origin either", l.into))); }
            (known, hop) = (l.commit, None);
            seen.push(l.into);
            continue;
        }
        let target = fetched_at(tree, &l.into, fetched).map_err(|detail| Synced { status: "error", detail, ..Default::default() })?;
        m.to = l.into;
        return Ok((target, m.to.clone(), m));
    }
}
/// Why the task's branch may not be moved now; None when it is at rest. In the finish line ("checking") its turn has
/// just ended, and herdr's status may still trail it.
pub fn not_at_rest(t: &Task, tree: &Path) -> Option<String> {
    if branch_of(tree) != t.s("branch") { return Some(format!("its worktree is not on its own branch {}", t.s("branch"))); }
    if !dirty(tree).is_empty() { return Some("its worktree has unsaved files".into()); }
    let busy = || h(t).agent_get(t.at("link").s("pane")).ok().flatten().is_some_and(|a| ["working", "blocked"].contains(&a.s("agent_status")));
    (t.s("stage") != "checking" && t.at("link").b("pane") && busy()).then(|| "its agent is in a turn".into())
}
/// A plain merge of the new base does: it holds the old one's commits already (a merge commit), or the branch was
/// brought over by its agent, after a conflict.
pub fn merges(tree: &Path, m: &Moved, target: &str) -> bool { holds(tree, &m.start, target) }
/// The command that brings a task's own commits over, as its agent runs it after a conflict.
pub fn command(m: &Moved, target: &str, branch: &str) -> String { format!("git rebase --onto {target} {} {branch}", m.start) }
/// The task's own commits on top of the new base, in its worktree. Undone when they conflict there, and when the branch
/// held merges whose result a rebase would not give again: what was settled in them is never dropped in silence.
pub fn rebase(t: &Task, tree: &Path, m: &mut Moved, r: Synced) -> Synced {
    let before = r.before.clone();
    m.rebased = true;
    m.merges = git_out(tree, &["rev-list", "--merges", "-n1", &format!("{}..{before}", m.start)]).map(|x| !x.is_empty()).unwrap_or(true);
    let args = ["-c", "rebase.autoStash=false", "-c", "rebase.rebaseMerges=false", "-c", "rebase.updateRefs=false", "-c", "rebase.forkPoint=false", "rebase", "--onto", &r.target, &m.start];
    let (status, out, err) = git_full(tree, &args, REBASE_MS);
    let back = |files: String, out: String| {
        let _ = git_out(tree, &["rebase", "--abort"]);
        if head_of(tree) != before { let _ = git_out(tree, &["reset", "--keep", &before]); }
        let restored = head_of(tree) == before && branch_of(tree) == t.s("branch") && dirty(tree).is_empty();
        Synced { status: "conflict", files, restored, out, ..r.clone() }
    };
    if status != 0 { return back(git_out(tree, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default(), [out.trim(), err.trim()].join("\n").trim().to_string()); }
    let head = head_of(tree);
    if m.merges {
        // The change as a whole, brought over in memory: what the commits one by one must come to as well.
        let (status, out, err) = git_full(tree, &["merge-tree", "--write-tree", "--name-only", "--no-messages", &format!("--merge-base={}", m.start), &r.target, &before], 60000);
        let mut l = out.lines().filter(|x| !x.is_empty());
        let whole = l.next().unwrap_or("").to_string();
        let files = if status == 0 { git_out(tree, &["diff", "--name-only", "--no-renames", &whole, &head]).ok() } else { Some(l.collect::<Vec<_>>().join("\n")) };
        if status != 0 || files.as_ref().is_none_or(|f| !f.is_empty()) { return back(files.unwrap_or_default(), if status == 0 { "The rebase went through, but it drops what a merge on the branch had settled in these files.".into() } else { err.trim().to_string() }); }
    }
    Synced { status: "merged", head, ..r }
}
/// The end of a move that went through: the task's pull request merges into the new base too. When GitHub refuses that,
/// the branch is put back and the move is tried again.
pub fn settle(root: &Path, t: &Task, tree: &Path, mut m: Moved, r: Synced) -> Synced {
    if r.status == "conflict" { return Synced { moved: Some(m), ..r }; }
    if r.status != "merged" && r.status != "current" { return r; }
    if t.b("pr") {
        let seen = gh(&["pr", "view", t.s("pr"), "--json", "state,baseRefName"], root, 60000);
        let v: Value = serde_json::from_str(&seen.stdout).unwrap_or(Value::Null);
        // GitHub closes a pull request whose base is deleted, or moves it to the new one itself.
        m.closed = v.s("state") == "CLOSED";
        if !m.closed && v.s("baseRefName") != m.to {
            let e = gh(&["pr", "edit", t.s("pr"), "--base", &m.to], root, 60000);
            if e.status != 0 {
                let _ = git_out(tree, &["reset", "--keep", &r.before]);
                let said = [e.stderr.trim(), e.stdout.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
                return Synced { status: "error", hold: format!("its pull request could not be moved to {} ({})", m.to, said.lines().next().unwrap_or("no answer")), detail: format!("gh pr edit {} --base {}:\n{said}", t.s("pr"), m.to), ..Default::default() };
            }
        }
    }
    let names = |range: &[&str]| git_out(tree, &[&["diff", "--name-only", "--no-renames"], range].concat()).ok().map(|x| lines(&x));
    let overlap = names(&[&r.before, &r.head]).zip(names(&[&m.start, &r.before])).map(|(theirs, own)| own.into_iter().filter(|f| theirs.contains(f)).collect());
    Synced { status: "merged", overlap, moved: Some(m), ..r }
}
/// What the task keeps of a move that went through, all of it in one write.
pub fn patch(t: &Obj, r: &Synced, p: &mut Obj) {
    let Some(m) = r.moved.as_ref().filter(|_| r.status == "merged") else { return };
    p.put("from", format!("origin/{}", m.to)); p.put("baseSha", r.target.clone());
    p.put("baseMoved", json!({ "from": m.from, "to": m.to, "pr": m.pr, "at": crate::clock::now() }));
    let mut own = t.o("settings").cloned().unwrap_or_default();
    own.put("workspace.from", m.to.clone()); p.put("settings", own);
    if m.rebased && t.b("reviewedHead") && t.s("reviewedHead") == r.before {
        p.put("reviewedHead", r.head.clone());
        // The review looked at the same change where main touched none of its files: its commit is the new one.
        let mut had = t.arr("reviews").to_vec();
        if r.overlap.as_ref().is_some_and(|o| o.is_empty()) { if let Some(last) = had.last_mut().filter(|e| e.s("head") == r.before) { last["head"] = json!(r.head); p.put("reviews", had); } }
    }
    // Closed with its base, it cannot be opened again: the finish line opens a new one.
    if m.closed { for k in ["pr", "prState", "prSeen", "prFailure", "prFeedbackSeen", "closesOnPr"] { p.put(k, Value::Null); } }
}
/// The line about the move on the task's question, after a space; "" for a task that never moved.
pub fn said(t: &Obj) -> String {
    let m = t.at("baseMoved");
    if !m.b("to") { return String::new(); }
    format!(" {} {}, so this lands on {} now.", m.s("from"), if m.b("pr") { format!("was merged ({})", m.s("pr")) } else { "is gone".into() }, m.s("to"))
}
