//! `archive.cleanup`: work that git's status does not show keeps the worktree too, and a task archived while its plan
//! waits for a yes goes on after a restore, in a worktree set up again.
use super::*;

#[test]
fn work_that_gits_status_does_not_show_keeps_it_too() {
    let w = cleaning();
    std::fs::write(w.root.join(".git/info/exclude"), ".claude/\n").unwrap();
    let t = work(&w, "nested", true);
    let wt = Path::new(t.s("worktree"));
    git(wt, &["worktree", "add", "-q", "--detach", ".claude/worktrees/x"]);
    std::fs::write(wt.join(".claude/worktrees/x/new.txt"), "x\n").unwrap();
    kept(&w, &t, "another worktree is in it: ");
    // a file git was told not to look at: unedited it holds nothing, edited it does
    let (same, edited) = (work(&w, "same", true), work(&w, "edited", true));
    for t in [&same, &edited] { git(Path::new(t.s("worktree")), &["update-index", "--skip-worktree", "a.txt"]); }
    std::fs::write(Path::new(edited.s("worktree")).join("a.txt"), "mine\n").unwrap();
    kept(&w, &edited, "uncommitted changes");
    archived(same.s("id"));
    assert!(!there(&same));
}

#[test]
fn a_plan_that_waits_goes_on_after_a_restore_with_its_worktree_set_up_again() {
    let w = cleaning_with(json!({ "plan.approve": "you", "workspace.setup": "echo ready > setup.log" }));
    unsafe { std::env::set_var("HERDR_PROJECTS_SANDBOX", "bwrap") }; // a plan's writer needs a read-only mount: said to be there
    std::fs::write(w.root.join(".git/info/exclude"), "*.log\n").unwrap();
    let plan = "# Plan\n\n1. Add f.txt.\n";
    let planned = |title: &str| {
        w.script(json!({ "worker": [{ "plan": plan, "note": "Written." }, { "plan": plan, "note": "Written again." }, { "files": { format!("{title}.txt"): "x\n" }, "commit": title, "note": "Built." }] }));
        let id = w.add(title);
        delegate(&id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "plan", "{}", t.at("failure"));
        archived(&id);
        assert!(!there(&t), "{}", task(&id).s("msg"));
        archive::restore(&id).unwrap();
        t
    };
    // a reply first: the plan is written once more, in a worktree that is read-only again; then the yes builds it
    let t = planned("replied");
    talk::tell(t.s("id"), "once more", false).unwrap();
    let c = settle(t.s("id"));
    assert_eq!(c.s("stage"), "plan", "{}", c.at("failure"));
    assert!(there(&t) && Path::new(t.s("worktree")).join("setup.log").exists() && sw::plan::lock::is_locked(&c));
    assert!(!c.at("plan").b("undone"), "{}", c.at("plan"));
    // what is changed before the yes is still seen, by the new worktree's own ignored files
    sw::plan::lock::unlock(&c);
    std::fs::write(Path::new(t.s("worktree")).join("early.log"), "x\n").unwrap();
    assert_eq!(sw::plan::untouched::changed(&c).unwrap(), vec!["early.log (ignored by git, added)"]);
    finish_line::approve(t.s("id"), None, false).unwrap();
    let c = settle(t.s("id"));
    assert_eq!(c.s("stage"), "approval", "{}", c.at("failure"));
    assert!(there(&t) && Path::new(t.s("worktree")).join("replied.txt").exists());
}
