//! `archive.cleanup`: archiving a task removes its worktree, by a done task's clean-up (cleanup.rs) with what an archive
//! asks besides: nothing is ended for it, so a worktree in use stays; every commit is at a remote or has landed, also
//! by a squash merge; no merge or rebase is under way; and no other task uses it. Its branch goes only once its work
//! has landed. The task says what went or why it was kept, also when its clean-up never ran (`never_ran`). A removed
//! one is made again from its branch when an agent starts on the restored task (delegate/remake.rs).
use super::cleanup::{cleanup_with, settle_ms, Opts};
use super::in_use::InUse;
use crate::clock::now;
use crate::delegate::remake::{self, REMOVED};
use crate::disk::gb;
use crate::flow::git::{has_origin, head_of};
use crate::herdr::busy::found;
use crate::json::*;
use crate::leftovers::{procs::{folder_of as pid_folder, in_folder, own_line}, then_say};
use crate::runner::{claim, outside, release, runner_alive, spawn_claimed};
use crate::store::fetch::quiet_git;
use crate::store::files::with_lock_wait;
use crate::store::repos::{branch_of, cwd_of, folder_of, git_out};
use crate::store::settings::lookup::setting;
use crate::store::tasks::{get, list, shared, update_wait, Change, ListOpts, Task};
use crate::sync;
use std::path::{Path, PathBuf};

/// How long one waits for the others of its repo: many tasks may be archived in one go.
const TURN_MS: i64 = 1_800_000;
const ASK_MS: u64 = 60_000;
/// On the task from its archive until its clean-up is through: when that was asked for.
pub const ASKED: &str = "clearAsked";
/// How long a clean-up asked for may take to start.
const START_MS: i64 = 30_000;

/// A task was archived: its worktree's clean-up, where the setting asks for one, as a job of its own.
pub fn after_archive(t: &Task) {
    if setting("archive.cleanup", Some(t)) != json!(true) || sync::tree_of(t).is_empty() { return; }
    let _ = update_wait(t.s("id"), 10000, |t| { t.put(ASKED, now()); Ok(Change::Write) });
    spawn_claimed("cleanup", t.s("id"), &["--archived"]);
}
/// The housekeeping pass's part: a clean-up that was asked for and has no runner (it did not start, or was ended from
/// outside) is said on its task, once. It is not tried again by itself, as any other that kept a worktree.
pub fn never_ran() {
    let lost = |t: &Task| t.b("archivedAt") && t.b(ASKED) && now() - t.i(ASKED) > START_MS && !runner_alive(t);
    for t in shared(ListOpts { archived: true, ..Default::default() }).iter().filter(|t| lost(t)) {
        if outside::asked().iter().any(|(job, id, _)| job == "cleanup" && id == t.s("id")) { continue; } // still to be started
        let _ = update_wait(t.s("id"), 10000, |t| {
            if !lost(t) { return Ok(Change::Keep); }
            t.del(ASKED);
            let wt = sync::tree_of(t);
            if !wt.is_empty() { say(t, "", vec![format!("{} (its clean-up did not start, or was cut off)", crate::store::marks::tilde(&wt))]); }
            Ok(Change::Write)
        });
    }
}
/// What a clean-up did and what it kept, on the task and in its line; what an earlier one kept is said anew.
fn say(t: &mut Task, said: &str, kept: Vec<String>) {
    let was = format!(" Kept: {}", strings(t.at("kept")).join(", "));
    let msg = if t.b("kept") { t.s("msg").replace(&was, "") } else { t.t("msg") };
    let said = if kept.is_empty() { said.to_string() } else { then_say(said, &format!("Kept: {}", kept.join(", "))) };
    t.put("msg", then_say(&msg, &said));
    if kept.is_empty() { t.del("kept"); } else { t.put("kept", kept); }
}
pub fn job(id: &str) {
    let Ok(Some(t)) = claim(id, "cleanup", |_| {}) else { return };
    if t.b("archivedAt") && !sync::tree_of(&t).is_empty() { let _ = with_lock_wait(&format!("archived:{}", folder_of(id).display()), TURN_MS, || { tidy(&t); Ok(()) }); }
    release(id, false);
}
fn tidy(t: &Task) {
    let (id, wt) = (t.s("id"), t.s("worktree"));
    let at = t.at("archivedAt").clone();
    let still = || get(id).is_some_and(|c| *c.at("archivedAt") == at);
    let c = cleanup_with(t, Opts { delete_branch: "merged", keep_unmerged: true, still: Some(&still), since: None, first: None, archived: true });
    let gone = !Path::new(wt).exists();
    let no_branch = !remake::has_branch(t);
    let size = match c.freed { Some((n, more)) if n >= 1_000_000 => format!(" ({}{})", if more { "at least " } else { "" }, gb(n)), _ => String::new() };
    let said = if !gone { String::new() }
        else if no_branch { format!("Removed its worktree{size} and its branch {}: its work has landed.", t.s("branch")) }
        else { format!("Removed its worktree{size}. Its branch {} stays: an agent started on it again gets a new worktree from it.", t.s("branch")) };
    let _ = update_wait(id, 10000, |t| {
        t.del(ASKED);
        say(t, &said, c.kept.clone());
        if !gone { return Ok(Change::Write); }
        t.put(REMOVED, now()); t.put("tidy", Value::Null);
        // Landed: as a done task that was cleaned up, its next start is a new round.
        if no_branch {
            crate::flow::task::clear_notes(t);
            t.put("worktree", Value::Null); t.put("cleaned", now());
            let s = t.at("link").at("socket").clone(); t.put("link", json!({ "socket": s }));
        }
        Ok(Change::Write)
    });
}

/// What keeps the worktree as it stands now, in words; asked again right before it goes.
pub(super) fn holds(t: &Task, wt: &Path) -> Option<String> {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let here = real(wt);
    let uses = |o: &Task| [PathBuf::from(o.s("worktree")), cwd_of(o)].iter().any(|p| !p.as_os_str().is_empty() && real(p).starts_with(&here));
    let others = list(ListOpts { attempts: true, ..Default::default() });
    if let Some(o) = others.iter().find(|o| o.s("id") != t.s("id") && o.s("attemptOf") != t.s("id") && uses(o)) { return Some(format!("{} uses it too", o.s("id"))); }
    let Ok(dir) = git_out(wt, &["rev-parse", "--absolute-git-dir"]).map(PathBuf::from) else { return Some("git could not look at it".into()) };
    let under_way = [("MERGE_HEAD", "a merge"), ("rebase-merge", "a rebase"), ("rebase-apply", "a rebase"), ("CHERRY_PICK_HEAD", "a cherry-pick"), ("REVERT_HEAD", "a revert"), ("sequencer", "a cherry-pick or revert"), ("BISECT_LOG", "a bisect")];
    if let Some((_, what)) = under_way.iter().find(|(f, _)| dir.join(f).exists()) { return Some(format!("{what} in progress")); }
    // Also what the repo's or your own git settings leave out of its status.
    match git_out(wt, &["-c", "core.fsmonitor=false", "status", "--porcelain", "--untracked-files=normal", "--ignore-submodules=none"]) {
        Ok(s) if s.is_empty() => {}
        Ok(_) => return Some("uncommitted changes".into()),
        Err(_) => return Some("git could not look at it".into()),
    }
    if marked_edits(wt) { return Some("uncommitted changes".into()); }
    // A worktree of its own in an ignored folder (an agent's, in `.claude/worktrees`) is work, not build output.
    let trees = git_out(wt, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    if let Some(p) = trees.lines().filter_map(|l| l.strip_prefix("worktree ")).map(|p| real(Path::new(p))).find(|p| *p != here && p.starts_with(&here)) { return Some(format!("another worktree is in it: {}", crate::store::marks::tilde(&p.display().to_string()))); }
    // Its space closed a moment ago: what ran in it may still be ending.
    let until = now() + settle_ms();
    // What this runs under too (the board, the shell it was opened from), which in_folder leaves out.
    let above: Vec<i32> = own_line().into_iter().filter(|p| pid_folder(*p).is_some_and(|d| real(&d).starts_with(&here))).collect();
    let mut runs = if above.is_empty() { in_folder(wt) } else { above.clone() };
    while above.is_empty() && !runs.is_empty() && now() < until { std::thread::sleep(std::time::Duration::from_millis(100)); runs = in_folder(wt); }
    (!runs.is_empty()).then(|| InUse { ctx: "", what: runs.into_iter().map(|p| found(p as i64)).collect() }.line(t.s("id")))
}
/// An edit to a file git was told not to look at (`update-index --skip-worktree`, `--assume-unchanged`): its status
/// says nothing of one. A file a sparse checkout left out is not there, and holds nothing.
fn marked_edits(wt: &Path) -> bool {
    let Ok(all) = git_out(wt, &["ls-files", "-v", "-s", "-z"]) else { return true };
    all.split('\0').filter(|e| e.starts_with(|c: char| c == 'S' || c.is_ascii_lowercase())).any(|e| {
        let Some((head, path)) = e.split_once('\t') else { return true };
        std::fs::symlink_metadata(wt.join(path)).is_ok() && git_out(wt, &["hash-object", "--", path]).ok().as_deref() != head.split(' ').nth(2)
    })
}
/// Whether the task's own work has landed, once nothing in the worktree would be lost: every commit it is on (its
/// branch's `tip`, and where the worktree stands) has landed or is at a remote. Err: why it is kept.
pub(super) fn landed(t: &Task, root: &Path, wt: &Path, tip: &str) -> Result<bool, String> {
    let at = head_of(wt);
    if at.is_empty() { return Err("git could not look at it".into()); }
    let done = |c: &str| !c.is_empty() && has_landed(t, root, c);
    let tip_landed = done(tip);
    let safe = |c: &str| none_of_its_own(t, root, c) || at_remote(root, t.s("branch"), c);
    if !tip.is_empty() && !tip_landed && !safe(tip) { return Err(format!("unmerged work on {}", t.s("branch"))); }
    if at != tip && !done(&at) && !safe(&at) { return Err(format!("unmerged work on {}", branch_of(wt))); } // on no branch: the commit
    Ok(tip_landed && !none_of_its_own(t, root, tip))
}
fn holds_commit(root: &Path, c: &str, r: &str) -> bool { !r.is_empty() && git_out(root, &["merge-base", "--is-ancestor", c, r]).is_ok() }
fn none_of_its_own(t: &Task, root: &Path, c: &str) -> bool { holds_commit(root, c, t.s("baseSha")) }
/// In the branch it lands on, as it is there now; in the commit the board merged (a squash leaves no trace of it in
/// that branch); or in the head of a merged pull request, as GitHub says.
fn has_landed(t: &Task, root: &Path, c: &str) -> bool {
    let onto = if sync::via_remote(root, t) { let b = sync::main_branch(root, t); let _ = sync::fetch_main(root, &b); format!("refs/remotes/origin/{b}") } else { "HEAD".into() };
    holds_commit(root, c, &onto) || holds_commit(root, c, t.s("landedHead"))
        || (has_origin(root) && t.b("branch") && sync::base_gone::landed::landed(root, t, root, t.s("branch"), c).is_ok())
}
/// On a branch of a remote, asked of the remote itself: the copy here may be of a branch that is gone there.
fn at_remote(root: &Path, own: &str, c: &str) -> bool {
    let remotes = git_out(root, &["remote"]).unwrap_or_default();
    let refs = git_out(root, &["for-each-ref", "--contains", c, "--format=%(refname:lstrip=2)", "refs/remotes"]).unwrap_or_default();
    let mut on: Vec<(&str, &str)> = refs.lines().filter_map(|r| remotes.lines().find_map(|m| Some((m, r.strip_prefix(m)?.strip_prefix('/')?)))).filter(|(_, b)| *b != "HEAD").collect();
    on.sort_by_key(|(_, b)| *b != own);
    on.into_iter().take(5).any(|(m, b)| {
        let there = quiet_git(root, &["ls-remote", m, &format!("refs/heads/{b}")], ASK_MS).ok().and_then(|o| o.split_whitespace().next().map(str::to_string)).unwrap_or_default();
        if there.is_empty() { return false; }
        if git_out(root, &["cat-file", "-e", &there]).is_err() { let _ = quiet_git(root, &["fetch", "--no-tags", m, &format!("refs/heads/{b}")], ASK_MS); }
        holds_commit(root, c, &there)
    })
}
