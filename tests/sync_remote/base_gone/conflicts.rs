//! A move to the new base that conflicts is undone and goes to the agent with the command to run, and so is one that
//! would drop what a merge on the branch had settled.
use super::*;

#[test]
fn a_move_that_conflicts_is_undone_and_goes_to_the_agent_with_the_command_to_run() {
    let w = pr_world(json!({}));
    let o = Other::new(&w);
    o.branch("develop", "origin/main"); let base = o.push("d.txt", "one\n");
    let id = waiting(&w, "develop", json!({ "a.txt": "from the agent\n" }));
    let before = task(&id);
    let was = head(&before);
    o.go(&["checkout", "-q", "main"]); o.push("a.txt", "from main\n");
    let pr = o.merged("develop", "main", "squash", 5);
    github(&w, &[&pr], "develop");
    later(&w);
    let t = settle(&id);
    let onto = origin(&w, "main");
    assert_eq!((t.s("stage"), t.at("failure").s("title")), ("working", "Merge conflict with main"), "{}", t.at("failure"));
    assert_eq!((head(&t), git(tree(&t), &["status", "--porcelain"]), git(tree(&t), &["symbolic-ref", "--short", "HEAD"])), (was.clone(), String::new(), before.t("branch")), "undone");
    assert_eq!((t.s("from"), t.s("baseSha"), origin(&w, t.s("branch"))), ("origin/develop", base.as_str(), was), "nothing moved");
    assert!(!gh_log(&w).contains("pr edit"), "{}", gh_log(&w));
    let said = prompts(&w, t.at("link").s("pane")).last().cloned().unwrap();
    let cmd = format!("git rebase --onto {onto} {base} {}", t.s("branch"));
    assert!(said.contains(&cmd) && said.contains("- a.txt"), "{said}");
    assert!(t.at("failure").s("next").contains(&cmd), "{}", t.at("failure"));
    // the agent runs it, settles the conflict and finishes: the task is moved
    assert!(common::worktrees::git(tree(&t), &["rebase", "--onto", &onto, &base, t.s("branch")]).is_err());
    std::fs::write(tree(&t).join("a.txt"), "both\n").unwrap();
    git(tree(&t), &["add", "-A"]); git(tree(&t), &["-c", "core.editor=true", "rebase", "--continue"]);
    w.script(json!({ "worker": [{ "note": "Settled it." }] }));
    set_status(&w, t.at("link").s("pane"), "idle");
    sw::actions::talk::tell(&id, "Go on.", false).unwrap();
    moved(&w, &id, "main", &["a.txt"]);
}

#[test]
fn what_was_settled_in_a_merge_on_the_branch_is_never_dropped_in_silence() {
    let w = pr_world(json!({}));
    let o = Other::new(&w);
    o.branch("develop", "origin/main"); o.push("d.txt", "one\n");
    let id = waiting(&w, "develop", json!({ "f.txt": "v1\n" }));
    let t = task(&id);
    // the base moved on, and the merge of it carries a change of its own
    o.push("e.txt", "two\n");
    git(tree(&t), &["fetch", "-q", "origin", "develop"]);
    git(tree(&t), &["merge", "-q", "--no-commit", "--no-ff", "FETCH_HEAD"]);
    std::fs::write(tree(&t).join("f.txt"), "v1, settled\n").unwrap();
    git(tree(&t), &["add", "-A"]); git(tree(&t), &["commit", "-qm", "merge"]);
    let was = head(&t);
    update(&id, |t| { t.put("reviewedHead", was.clone()); Ok(Change::Write) }).unwrap();
    let pr = o.merged("develop", "main", "squash", 5);
    github(&w, &[&pr], "develop");
    later(&w);
    let t = settle(&id);
    assert_eq!((t.s("stage"), head(&t)), ("working", was.clone()), "{} {}", t.at("failure"), t.s("msg"));
    let said = prompts(&w, t.at("link").s("pane")).last().cloned().unwrap();
    assert!(said.contains("- f.txt") && said.contains(&format!("git diff {was}")), "{said}");
}

#[test]
fn a_conflict_after_a_merge_commit_is_the_usual_one_with_the_new_base() {
    let w = pr_world(json!({}));
    let o = Other::new(&w);
    o.branch("develop", "origin/main"); o.push("d.txt", "one\n");
    let id = waiting(&w, "develop", json!({ "a.txt": "from the agent\n" }));
    let was = head(&task(&id));
    o.go(&["checkout", "-q", "main"]); o.push("a.txt", "from main\n");
    let pr = o.merged("develop", "main", "merge", 5);
    github(&w, &[&pr], "develop");
    later(&w);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("failure").s("title"), head(&t)), ("working", "Merge conflict with main", was), "{}", t.at("failure"));
    let said = prompts(&w, t.at("link").s("pane")).last().cloned().unwrap();
    assert!(said.contains("conflicts with origin/main") && said.contains(&format!("Target commit: {}", origin(&w, "main"))) && !said.contains("rebase"), "{said}");
}
