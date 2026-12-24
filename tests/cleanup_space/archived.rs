//! `archive.cleanup`: archiving a task removes its worktree where nothing is lost by it, and says so on the task; one
//! that is kept says why. Its branch stays unless its work has landed, and a restored task gets its worktree again
//! from it. Off, the built-in value, archiving keeps the worktree.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Command, Stdio};
use sw::actions::{archive, finish_line, talk};
use sw::json::*;
use sw::store::settings::{change::set_value, lookup::Scope};

/// Work git's status does not show, and a task archived while its plan waits.
mod more;
/// The clean-up started by the real program, and one that never ran.
mod started;

fn on(scope: &Scope) { set_value("archive.cleanup", &json!(true), scope).unwrap(); }
/// A world with an origin, the setting on, and `merge.by none`: work lands through code review on GitHub.
fn cleaning() -> World { cleaning_with(json!({})) }
fn cleaning_with(more: Value) -> World {
    let mut s = json!({ "review.when": "never", "archive.cleanup": true });
    for (k, v) in more.as_object().unwrap() { s[k] = v.clone(); }
    world_with(Opts { repo: true, origin: true, settings: s, ..Default::default() })
}
/// A task whose work waits for you, one commit on its branch, pushed or not.
fn work(w: &World, title: &str, pushed: bool) -> Obj {
    // Not the title: a squash of it made in the same second would be the very same commit.
    w.script(json!({ "worker": [{ "files": { format!("{title}.txt"): "x\n" }, "commit": format!("work on {title}"), "note": "Did it." }] }));
    let id = w.add(title);
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    let there = !git(&w.root, &["ls-remote", "origin", t.s("branch")]).is_empty();
    if pushed && !there { git(&w.root, &["push", "-q", "origin", t.s("branch")]); }
    if !pushed && there { git(&w.root, &["push", "-q", "origin", "--delete", t.s("branch")]); }
    t
}
fn archived(id: &str) -> Obj { archive::archive(id).unwrap(); settle(id) }
fn there(t: &Obj) -> bool { Path::new(t.s("worktree")).exists() }
fn branch(w: &World, t: &Obj) -> bool { !git(&w.root, &["branch", "--list", t.s("branch")]).is_empty() }
/// Kept, with these words, on the task and in its line; its branch too.
fn kept(w: &World, t: &Obj, why: &str) {
    let c = archived(t.s("id"));
    let k = strings(c.at("kept")).join(", ");
    assert!(c.b("archivedAt") && there(t) && branch(w, t), "{}", c.s("msg"));
    assert!(k.contains(why) && c.s("msg").contains(&format!("Kept: {k}")) && !c.s("msg").contains("Removed"), "{why}: {}", c.s("msg"));
}
fn strings(v: &Value) -> Vec<String> { v.as_array().map(|a| a.iter().map(text).collect()).unwrap_or_default() }

#[test]
fn off_an_archive_keeps_the_worktree_and_a_repo_or_a_task_can_say_its_own() {
    let w = cleaning_with(json!({ "archive.cleanup": false }));
    let t = work(&w, "off", true);
    let c = archived(t.s("id"));
    assert!(there(&t) && !c.b("kept") && !c.s("msg").contains("worktree"), "{}", c.s("msg"));
    // turned on later, one archived before is left alone
    on(&Scope::you());
    archive::archive(t.s("id")).unwrap();
    settle(t.s("id"));
    assert!(there(&t));
    // the repo says no, one task of it yes
    set_value("archive.cleanup", &json!(false), &Scope::repo("proj")).unwrap();
    let (a, b) = (work(&w, "repo", true), work(&w, "own", true));
    on(&Scope::task(&b));
    archived(a.s("id")); archived(b.s("id"));
    assert!(there(&a) && !there(&b));
}

#[test]
fn on_a_clean_pushed_worktree_goes_with_its_ignored_files_and_its_branch_stays() {
    let w = cleaning();
    let t = work(&w, "clean", true);
    std::fs::write(w.root.join(".git/info/exclude"), "*.log\n").unwrap();
    std::fs::write(Path::new(t.s("worktree")).join("test.log"), vec![7u8; 3_000_000]).unwrap();
    archive::archive(t.s("id")).unwrap();
    // while it is being removed, a restore waits
    assert!(archive::restore(t.s("id")).unwrap_err().msg.contains("busy cleaning up"));
    let c = settle(t.s("id"));
    assert!(!there(&t) && branch(&w, &t) && !c.b("kept"), "{}", c.s("msg"));
    assert!(c.s("msg").contains("Removed its worktree (") && c.s("msg").contains(&format!("Its branch {} stays", t.s("branch"))), "{}", c.s("msg"));
    assert!(!git(&w.root, &["ls-remote", "origin", t.s("branch")]).is_empty(), "the branch at origin is never touched");
    assert!(!calls(&w).iter().any(|c| c.contains("--force")));
}

#[test]
fn what_would_be_lost_keeps_the_worktree_and_says_what() {
    let w = cleaning();
    let t = work(&w, "unsaved", true);
    std::fs::write(Path::new(t.s("worktree")).join("new.txt"), "x\n").unwrap();
    kept(&w, &t, "uncommitted changes");
    // git told to say nothing of untracked files: it is still there to lose
    let t = work(&w, "hidden", true);
    git(&w.root, &["config", "status.showUntrackedFiles", "no"]);
    std::fs::write(Path::new(t.s("worktree")).join("new.txt"), "x\n").unwrap();
    kept(&w, &t, "uncommitted changes");
    git(&w.root, &["config", "--unset", "status.showUntrackedFiles"]);
    let t = work(&w, "unpushed", false);
    kept(&w, &t, &format!("unmerged work on {}", t.s("branch")));
    // pushed once, but gone at origin since: the copy of it here proves nothing
    let t = work(&w, "stale", true);
    git(&w.root, &["fetch", "-q", "origin"]);
    git(&w.base.join("origin.git"), &["update-ref", "-d", &format!("refs/heads/{}", t.s("branch"))]);
    kept(&w, &t, &format!("unmerged work on {}", t.s("branch")));
    // a commit on no branch at all, in the worktree only
    let t = work(&w, "detached", true);
    let wt = Path::new(t.s("worktree"));
    git(wt, &["checkout", "-q", "--detach"]);
    git(wt, &["commit", "-q", "--allow-empty", "-m", "loose"]);
    kept(&w, &t, &format!("unmerged work on {}", git(wt, &["rev-parse", "--short=7", "HEAD"])));
}

#[test]
fn a_merge_or_a_rebase_under_way_keeps_it_also_with_nothing_changed() {
    let w = cleaning();
    let t = work(&w, "merging", true);
    let wt = Path::new(t.s("worktree"));
    git(&w.root, &["commit", "-q", "--allow-empty", "-m", "main moved"]);
    git(wt, &["merge", "-q", "--no-commit", "--no-ff", "main"]);
    assert_eq!(git(wt, &["status", "--porcelain"]), "");
    kept(&w, &t, "a merge in progress");
    let t = work(&w, "rebasing", true);
    let wt = Path::new(t.s("worktree"));
    let dir = git(wt, &["rev-parse", "--absolute-git-dir"]);
    std::fs::create_dir(Path::new(&dir).join("rebase-merge")).unwrap();
    kept(&w, &t, "a rebase in progress");
}

#[test]
fn a_process_in_it_or_another_task_on_it_keeps_it_and_nothing_is_ended() {
    let w = cleaning();
    let t = work(&w, "used", true);
    let mut server = Command::new("sleep").arg("60").current_dir(t.s("worktree")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    kept(&w, &t, &format!("its space is in use: sleep 60 (pid {})", server.id()));
    let runs = server.try_wait().unwrap().is_none();
    let _ = server.kill(); let _ = server.wait();
    assert!(runs);
    let t = work(&w, "shared", true);
    let other = w.add("Beside it");
    sw::store::tasks::set(&other, json!({ "worktree": t.s("worktree") })).unwrap();
    kept(&w, &t, &format!("{other} uses it too"));
    // that one archived too, nothing keeps it: archived again, it goes, and its line no longer says it was kept
    sw::store::tasks::set(&other, json!({ "worktree": null })).unwrap();
    archive::restore(t.s("id")).unwrap();
    let c = archived(t.s("id"));
    assert!(!there(&t) && !c.b("kept") && !c.s("msg").contains("Kept:"), "{}", c.s("msg"));
}

#[test]
fn a_space_herdr_did_not_close_keeps_it() {
    let w = cleaning();
    let t = work(&w, "open", true);
    w.patch(|s| s["workspaceCloseFails"] = json!(true));
    kept(&w, &t, "herdr did not close its space");
}

#[test]
fn a_squash_merged_branch_counts_as_landed_and_goes_too() {
    // merged by the board into your checkout, its space and worktree kept when it was done
    let w = cleaning_with(json!({ "workspace.cleanup": false, "merge.pr": false }));
    let t = work(&w, "squashed", false);
    finish_line::approve(t.s("id"), None, false).unwrap();
    let d = settle(t.s("id"));
    assert_eq!(d.s("stage"), "done", "{}", d.at("failure"));
    assert!(there(&t) && !git(&w.root, &["branch", "--contains", t.s("branch")]).contains("main"));
    let c = archived(t.s("id"));
    assert!(!there(&t) && !branch(&w, &t) && c.b("cleaned"), "{}", c.s("msg"));
    assert!(c.s("msg").contains("its work has landed"), "{}", c.s("msg"));
    // merged on GitHub, its branch deleted there: GitHub says so
    let t = work(&w, "reviewed", false);
    let head = git(&w.root, &["rev-parse", t.s("branch")]);
    w.gh_says(json!({ "prs": [{ "number": 7, "url": "https://github.com/o/r/pull/7", "state": "MERGED", "baseRefName": "main", "headRefOid": head, "mergeCommit": { "oid": "" } }] }));
    git(&w.root, &["remote", "set-url", "--push", "origin", &w.base.join("origin.git").display().to_string()]);
    git(&w.root, &["remote", "set-url", "origin", "https://github.com/o/r.git"]);
    git(&w.root, &["config", &format!("url.{}.insteadOf", w.base.join("origin.git").display()), "https://github.com/o/r.git"]);
    let c = archived(t.s("id"));
    assert!(!there(&t) && !branch(&w, &t), "{}", c.s("msg"));
    // work that came after the merge landed nowhere
    let t = work(&w, "later", false);
    let head = git(&w.root, &["rev-parse", t.s("branch")]);
    git(Path::new(t.s("worktree")), &["commit", "-q", "--allow-empty", "-m", "more"]);
    w.gh_says(json!({ "prs": [{ "number": 8, "url": "https://github.com/o/r/pull/8", "state": "MERGED", "baseRefName": "main", "headRefOid": head, "mergeCommit": { "oid": "" } }] }));
    kept(&w, &t, &format!("unmerged work on {}", t.s("branch")));
}

#[test]
fn a_restored_task_gets_its_worktree_again_from_its_branch_set_up_as_a_fresh_one() {
    let w = cleaning_with(json!({ "workspace.setup": "echo ready > setup.log" }));
    std::fs::write(w.root.join(".git/info/exclude"), "*.log\n").unwrap();
    let t = work(&w, "back", true);
    archived(t.s("id"));
    assert!(!there(&t));
    let r = archive::restore(t.s("id")).unwrap();
    assert!(r.s("stage") == "approval" && !r.s("msg").contains("is gone") && !there(&t), "{}", r.s("msg"));
    w.script(json!({ "worker": [{ "files": { "more.txt": "x\n" }, "commit": "more", "note": "Did more." }] }));
    talk::tell(t.s("id"), "go on", false).unwrap();
    let c = settle(t.s("id"));
    let wt = Path::new(t.s("worktree"));
    assert_eq!((c.s("stage"), c.s("worktree"), c.s("branch")), ("approval", t.s("worktree"), t.s("branch")), "{}", c.at("failure"));
    assert!(wt.join("back.txt").exists() && wt.join("more.txt").exists() && wt.join("setup.log").exists());
}

#[test]
fn a_restored_task_approved_with_no_agent_started_merges_from_its_own_worktree() {
    let w = cleaning_with(json!({ "merge.pr": false }));
    let t = work(&w, "yes", true);
    archived(t.s("id"));
    archive::restore(t.s("id")).unwrap();
    finish_line::approve(t.s("id"), None, false).unwrap();
    let c = settle(t.s("id"));
    assert_eq!(c.s("stage"), "done", "{}", c.at("failure"));
    assert!(git(&w.root, &["ls-files"]).contains("yes.txt"));
}

#[test]
fn a_restored_task_whose_branch_is_gone_says_so_and_begins_afresh() {
    let w = cleaning();
    let t = work(&w, "lost", true);
    archived(t.s("id"));
    git(&w.root, &["branch", "-D", t.s("branch")]);
    let r = archive::restore(t.s("id")).unwrap();
    assert!(r.s("msg").contains(&format!("Its branch {} is gone", t.s("branch"))), "{}", r.s("msg"));
    w.script(json!({ "worker": [{ "files": { "anew.txt": "x\n" }, "commit": "anew", "note": "Did it anew." }] }));
    let said = talk::tell(t.s("id"), "again", false).unwrap().msg;
    assert!(said.contains("new round"), "{said}");
    let c = settle(t.s("id"));
    assert_eq!(c.s("stage"), "approval", "{}", c.at("failure"));
    assert!(there(&c) && !c.b("treeRemoved") && c.s("worktree") != w.root_str());
    // the old one may still be at origin: the new round has a name of its own
    assert_eq!(c.t("branch"), format!("{}-2", t.s("branch")));
}

#[test]
fn archive_done_and_archive_done_after_follow_it() {
    let w = cleaning_with(json!({ "workspace.cleanup": false }));
    sw::clock::set(Some(1_800_000_000_000));
    let (a, b) = (work(&w, "swept", true), work(&w, "aged", true));
    let done = |t: &Obj| { sw::store::tasks::set(t.s("id"), json!({ "stage": "done" })).unwrap(); };
    done(&a);
    assert_eq!(sw::actions::archive_done::archive_done(None).unwrap().archived, vec![a.t("id")]);
    settle(a.s("id"));
    assert!(!there(&a) && branch(&w, &a), "{}", task(a.s("id")).s("msg"));
    done(&b);
    set_value("archive.doneAfter", &json!("1d"), &Scope::you()).unwrap();
    sw::clock::advance(86_460_000);
    let _ = std::fs::remove_dir_all(sw::store::files::data_dir().join("stamps"));
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    let c = settle(b.s("id"));
    assert!(c.b("archivedAt") && !there(&b) && branch(&w, &b), "{}", c.s("msg"));
}
