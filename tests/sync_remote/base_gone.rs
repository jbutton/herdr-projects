//! The branch a task started from is gone at origin (sync/base_gone.rs): merged there by a merge, a squash or a rebase,
//! the task moves to the branch it was merged into with its own commits alone, its pull request too; not merged, you
//! are asked once, and your answer (`workspace.from` on the task) moves it. A chain of two such branches, and a base
//! that was another task's branch. A move that conflicts: base_gone/conflicts.rs.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use sw::actions::finish_line;
use sw::json::*;
use sw::store::settings::change::set_value;
use sw::store::settings::lookup::Scope;
use sw::store::tasks::{update, Change};

mod conflicts;

const PR: &str = "https://github.com/o/r/pull/7";
fn tree(t: &Obj) -> &Path { Path::new(t.s("worktree")) }
fn head(t: &Obj) -> String { git(tree(t), &["rev-parse", "HEAD"]) }
fn bare(w: &World) -> PathBuf { w.base.join("origin.git") }
fn origin(w: &World, b: &str) -> String { git(&bare(w), &["rev-parse", &format!("refs/heads/{b}")]) }
fn sync_jobs() -> usize { sw::runner::JOBS.with(|j| j.borrow().iter().filter(|(job, _, _)| job == "sync").count()) }
/// What the board does by itself every two minutes and on every pass, an hour from now: no pause holds a retry back.
fn later(w: &World) { sw::clock::advance(3_600_000); sw::runner::JOBS.with(|j| j.borrow_mut().clear()); sw::housekeeping::fetch_mains(); sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); }
/// Someone else's clone of the remote, on `branch` (made from `from` when it is new).
struct Other(PathBuf);
impl Other {
    fn new(w: &World) -> Other { let d = w.base.join("someone"); git(&w.base, &["clone", "-q", &bare(w).display().to_string(), &d.display().to_string()]); Other(d) }
    fn go(&self, a: &[&str]) -> String { git(&self.0, a) }
    fn branch(&self, b: &str, from: &str) { self.go(&["checkout", "-q", "-b", b, from]); }
    fn push(&self, file: &str, body: &str) -> String {
        std::fs::write(self.0.join(file), body).unwrap();
        self.go(&["add", "-A"]); self.go(&["commit", "-qm", file]); self.go(&["push", "-q", "origin", "HEAD"]);
        self.go(&["rev-parse", "HEAD"])
    }
    /// `b` merged into `into` as GitHub does it by `how`, and deleted: what GitHub then says of its pull request `n`.
    fn merged(&self, b: &str, into: &str, how: &str, n: i64) -> Value {
        self.go(&["fetch", "-q", "origin"]);
        let tip = self.go(&["rev-parse", &format!("origin/{b}")]);
        self.go(&["checkout", "-q", "-B", into, &format!("origin/{into}")]);
        match how {
            "merge" => { self.go(&["merge", "-q", "--no-ff", "-m", "merged", &tip]); }
            "squash" => { self.go(&["merge", "-q", "--squash", &tip]); self.go(&["commit", "-qm", "squashed"]); }
            _ => { self.go(&["cherry-pick", &format!("{into}..{tip}")]); self.go(&["commit", "-q", "--amend", "-m", "rebased"]); }
        }
        self.go(&["push", "-q", "origin", into, &format!("{tip}:refs/pull/{n}/head")]); // GitHub keeps a pull request's commits
        self.go(&["push", "-q", "origin", "--delete", b]);
        json!({ "number": n, "url": format!("https://github.com/o/r/pull/{n}"), "state": "MERGED", "headRefName": b, "baseRefName": into, "headRefOid": tip, "mergeCommit": { "oid": self.go(&["rev-parse", "HEAD"]) } })
    }
}
fn pr_world(settings: Value) -> World {
    let mut s = json!({ "review.when": "never" });
    for (k, v) in settings.as_object().cloned().unwrap_or_default() { s[k] = v; }
    world_with(Opts { repo: true, origin: true, settings: s, ..Default::default() })
}
/// A task from `base`, waiting for your approval, with the file it wrote.
fn waiting(w: &World, base: &str, files: Value) -> String {
    w.script(json!({ "worker": [{ "files": files, "commit": "own work", "note": "Did it." }, { "note": null, "status": "working" }] }));
    let id = w.add("On a base");
    delegate_with(&id, json!({ "workspace.from": base }));
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("pr")), ("approval", PR), "{}", t.at("failure"));
    id
}
/// GitHub's answers: the merged pull requests, and the task's own one, open into `base`.
fn github(w: &World, prs: &[&Value], base: &str) { w.gh_says(json!({ "origin": bare(w).display().to_string(), "prs": prs, "view": { "state": "OPEN", "baseRefName": base, "statusCheckRollup": [], "comments": [], "reviews": [], "author": { "login": "me" } } })); }
/// The task lands on `into` now: the base, the start and the reviewed commit all say so, and the branch adds `own` alone.
fn moved(w: &World, id: &str, into: &str, own: &[&str]) -> Obj {
    let t = settle(id);
    let onto = origin(w, into);
    assert_eq!((t.s("stage"), t.at("syncBlocked")), ("approval", &Value::Null), "{} {}", t.at("failure"), t.s("msg"));
    assert_eq!((t.s("from"), t.s("baseSha"), t.s("syncedTo")), (format!("origin/{into}").as_str(), onto.as_str(), onto.as_str()));
    assert_eq!((t.s("reviewedHead"), t.s("prHead"), origin(w, t.s("branch")).as_str()), (head(&t).as_str(), head(&t).as_str(), head(&t).as_str()), "reviewed and pushed as it is now");
    assert_eq!(git(tree(&t), &["diff", "--name-only", &onto, "HEAD"]).lines().collect::<Vec<_>>(), own);
    assert_eq!(git(tree(&t), &["log", "--no-merges", "--format=%s", &format!("{onto}..HEAD")]), "own work", "its own commits alone");
    assert_eq!(sw::sync::lands_on(&t), into);
    assert_eq!(git(tree(&t), &["status", "--porcelain"]), "");
    t
}

fn a_merged_base(how: &str) {
    let w = pr_world(json!({}));
    let o = Other::new(&w);
    o.branch("develop", "origin/main"); o.push("d.txt", "one\n"); o.push("d.txt", "one\ntwo\n");
    let id = waiting(&w, "develop", json!({ "f.txt": "v1\n" }));
    o.go(&["checkout", "-q", "main"]); o.push("m.txt", "main went on\n");
    let pr = o.merged("develop", "main", how, 5);
    github(&w, &[&pr], "develop");
    later(&w);
    let t = moved(&w, &id, "main", &["f.txt"]);
    assert!(gh_log(&w).contains(&format!("pr edit {PR} --base main")), "{}", gh_log(&w));
    assert!(t.s("msg").contains("develop was merged (#5), so this lands on main now"), "{}", t.s("msg"));
    assert_eq!(prompts(&w, t.at("link").s("pane")).len(), 1, "its agent hears nothing");
    // and it is over: nothing is tried again, and it can be approved
    later(&w);
    assert_eq!(sync_jobs(), 0);
    github(&w, &[&pr], "main");
    finish_line::approve(&id, None, false).unwrap();
    assert_eq!(settle(&id).s("stage"), "done", "{}", task(&id).at("failure"));
}
#[test]
fn a_base_merged_with_a_merge_commit_and_deleted_is_followed() { a_merged_base("merge"); }
#[test]
fn a_base_merged_by_squash_and_deleted_is_followed() { a_merged_base("squash"); }
#[test]
fn a_base_merged_by_rebase_and_deleted_is_followed() { a_merged_base("rebase"); }

#[test]
fn a_chain_of_two_merged_bases_is_followed_to_the_branch_that_is_still_there() {
    let w = pr_world(json!({}));
    let o = Other::new(&w);
    o.branch("first", "origin/main"); o.push("a1.txt", "a\n");
    o.branch("second", "first"); o.push("b1.txt", "b\n");
    let id = waiting(&w, "second", json!({ "f.txt": "v1\n" }));
    let two = o.merged("second", "first", "squash", 6);
    let one = o.merged("first", "main", "squash", 5);
    github(&w, &[&two, &one], "second");
    later(&w);
    let t = moved(&w, &id, "main", &["f.txt"]);
    assert!(t.s("msg").contains("second was merged (#6), so this lands on main now"), "{}", t.s("msg"));
}

#[test]
fn a_base_that_was_another_tasks_branch_is_found_on_the_board_and_a_review_stands() {
    let w = pr_world(json!({ "review.when": "repos" }));
    let first = waiting(&w, "main", json!({ "a1.txt": "a\n" }));
    let base = task(&first).t("branch");
    let id = waiting(&w, &base, json!({ "f.txt": "v1\n" }));
    let o = Other::new(&w);
    let pr = o.merged(&base, "main", "squash", 5);
    update(&first, |t| { t.put("stage", "done"); t.put("prMerged", true); t.put("mergeCommit", pr.at("mergeCommit").at("oid").clone()); Ok(Change::Write) }).unwrap();
    github(&w, &[], &base);
    w.gh.log.borrow_mut().clear();
    later(&w);
    let t = moved(&w, &id, "main", &["f.txt"]);
    assert!(!gh_log(&w).contains(&format!("--head {base}")), "GitHub is not asked: {}", gh_log(&w));
    assert_eq!((t.i("reviewRound"), t.at("review").s("head"), t.arr("reviews").last().unwrap().s("head")), (1, head(&t).as_str(), head(&t).as_str()), "the review stands, on the moved commit");
}

#[test]
fn a_base_deleted_without_a_merge_asks_once_which_branch_to_use_and_the_answer_moves_the_task() {
    let w = pr_world(json!({}));
    let o = Other::new(&w);
    o.branch("develop", "origin/main"); o.push("d.txt", "one\n");
    let id = waiting(&w, "develop", json!({ "f.txt": "v1\n" }));
    let was = head(&task(&id));
    o.go(&["push", "-q", "origin", "--delete", "develop"]);
    // an older branch of that name was merged once: it never held what this task started from
    let old = json!({ "number": 2, "url": "https://github.com/o/r/pull/2", "state": "MERGED", "headRefName": "develop", "baseRefName": "main", "headRefOid": origin(&w, "main"), "mergeCommit": { "oid": origin(&w, "main") } });
    github(&w, &[&old], "develop");
    later(&w);
    let t = settle(&id);
    let why = t.at("syncBlocked").t("why");
    assert!(t.s("stage") == "approval" && why.starts_with("Which branch should this land on? develop is gone at origin, and no merged pull request of it was found"), "{} {why}", t.s("stage"));
    assert!(why.contains(&format!("herdr-projects set workspace.from <branch> --task {id}")) && t.s("msg").starts_with("Which branch") && !t.s("msg").contains("keeps trying"), "{}", t.s("msg"));
    assert_eq!(sw::notify::event_of(&t), "needs you");
    assert!(!finish_line::approve(&id, None, false).unwrap_err().msg.contains("keeps trying"));
    // asked once: nothing is tried again
    w.gh.log.borrow_mut().clear();
    later(&w); later(&w);
    assert_eq!((sync_jobs(), gh_log(&w).contains("--state merged")), (0, false));
    assert_eq!((head(&t), t.s("from")), (was, "origin/develop"));
    // a branch origin does not have is no answer; one it has is
    let answer = |b: &str| { set_value("workspace.from", &json!(b), &Scope::task(&task(&id))).unwrap(); later(&w); };
    answer("nope");
    assert!(settle(&id).at("syncBlocked").s("why").contains("nope is not at origin either"), "{}", task(&id).at("syncBlocked"));
    later(&w);
    assert_eq!(sync_jobs(), 0);
    answer("main");
    let t = moved(&w, &id, "main", &["f.txt"]);
    assert!(t.s("msg").contains("develop is gone, so this lands on main now"), "{}", t.s("msg"));
}

#[test]
fn github_that_cannot_say_is_asked_once_and_a_finished_turn_waits_unreviewed() {
    let w = pr_world(json!({ "review.when": "repos" }));
    let o = Other::new(&w);
    o.branch("develop", "origin/main"); o.push("d.txt", "one\n");
    w.script(json!({ "worker": [{ "note": "Which one?" }, { "files": { "f.txt": "v1\n" }, "commit": "own work", "note": "Did it." }] }));
    let id = w.add("Asked");
    delegate_with(&id, json!({ "workspace.from": "develop" }));
    assert_eq!(settle(&id).s("stage"), "asks");
    let pr = o.merged("develop", "main", "squash", 5);
    w.gh_says(json!({ "noLogin": true }));
    sw::actions::talk::tell(&id, "The first one.", false).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.b("review"), t.at("failure")), ("approval", false, &Value::Null));
    assert!(t.at("syncBlocked").s("why").contains("GitHub could not say whether it was merged"), "{}", t.at("syncBlocked"));
    // answered: the rest of the line runs, with the pull request opened into the new base
    github(&w, &[&pr], "main");
    set_value("workspace.from", &json!("main"), &Scope::task(&task(&id))).unwrap();
    later(&w);
    let t = moved(&w, &id, "main", &["f.txt"]);
    assert!(t.at("review").b("pass") && gh_log(&w).contains("--base main"), "{}", gh_log(&w));
}

#[test]
fn nothing_moves_while_its_agent_is_in_a_turn_or_its_worktree_has_unsaved_files_nor_when_github_keeps_the_pull_request() {
    let w = pr_world(json!({ "merge.sync": "approve" }));
    let o = Other::new(&w);
    o.branch("develop", "origin/main"); o.push("d.txt", "one\n");
    let id = waiting(&w, "develop", json!({ "f.txt": "v1\n" }));
    let was = head(&task(&id));
    let pr = o.merged("develop", "main", "squash", 5);
    github(&w, &[&pr], "develop");
    let t = task(&id);
    let still = |t: &Obj| assert_eq!((head(t), t.s("from"), git(tree(t), &["symbolic-ref", "--short", "HEAD"])), (was.clone(), "origin/develop", t.t("branch")));
    // looked at in the moment before the board has seen either: the sync itself refuses
    let refused = |why: &str| { let r = sw::sync::sync_main(&t, t.s("worktree")); assert_eq!(sw::sync::held_why(&r), why); still(&t); };
    std::fs::write(tree(&t).join("new.txt"), "unsaved\n").unwrap();
    refused("its worktree has unsaved files");
    std::fs::remove_file(tree(&t).join("new.txt")).unwrap();
    let agent = |status: &str| w.patch(|s| for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == t.at("link").s("pane") { p["agent"]["status"] = json!(status); } });
    let rest = agent_of(&w, t.at("link").s("pane")).t("status");
    agent("working");
    refused("its agent is in a turn");
    agent(&rest);
    // the pull request cannot be moved: the branch is put back
    let mut cfg = w.gh.cfg.borrow().clone(); cfg["editFail"] = json!("HTTP 502"); w.gh_says(cfg);
    later(&w);
    let t = settle(&id);
    assert_eq!(t.at("syncBlocked").s("why"), "its pull request could not be moved to main (HTTP 502)", "{}", t.s("msg"));
    still(&t);
    // and with everything in place it moves, also where main is only merged after your yes
    github(&w, &[&pr], "develop");
    later(&w);
    moved(&w, &id, "main", &["f.txt"]);
}

#[test]
fn a_pull_request_github_closed_with_its_base_is_replaced_by_a_new_one() {
    let w = pr_world(json!({}));
    let o = Other::new(&w);
    o.branch("develop", "origin/main"); o.push("d.txt", "one\n");
    let id = waiting(&w, "develop", json!({ "f.txt": "v1\n" }));
    let pr = o.merged("develop", "main", "squash", 5);
    github(&w, &[&pr], "develop");
    let mut cfg = w.gh.cfg.borrow().clone(); cfg["view"]["state"] = json!("CLOSED"); w.gh_says(cfg);
    w.gh.log.borrow_mut().clear();
    later(&w);
    moved(&w, &id, "main", &["f.txt"]);
    assert!(gh_log(&w).contains("pr create --draft") && gh_log(&w).contains("--base main") && !gh_log(&w).contains("pr edit"), "{}", gh_log(&w));
}

#[test]
fn with_no_pull_request_of_its_own_it_moves_after_your_yes_too_and_is_pushed_to_the_new_base() {
    let w = pr_world(json!({ "merge.pr": false }));
    let o = Other::new(&w);
    o.branch("develop", "origin/main"); o.push("d.txt", "one\n");
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "own work", "note": "Did it." }] }));
    let id = w.add("No PR");
    delegate_with(&id, json!({ "workspace.from": "develop" }));
    assert_eq!(settle(&id).s("stage"), "approval", "{}", task(&id).at("failure"));
    let pr = o.merged("develop", "main", "squash", 5);
    github(&w, &[&pr], "develop");
    let onto = origin(&w, "main");
    finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("msg")), ("done", "Merged into main at origin."), "{}", t.at("failure"));
    assert_eq!((git(&bare(&w), &["rev-parse", "main^"]), git(&bare(&w), &["diff", "--name-only", "main^", "main"])), (onto, "f.txt".into()));
    assert!(!gh_log(&w).contains("pr edit"), "{}", gh_log(&w));
}
