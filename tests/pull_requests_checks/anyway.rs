//! `approve --anyway` past GitHub's failed checks is for the commit and the failed checks you were shown: another commit
//! (main merged in), or another check that failed since, waits for you again and never goes to the agent.
use super::*;

fn build(conclusion: &str) -> Value { json!({ "__typename": "CheckRun", "name": "build", "status": "COMPLETED", "conclusion": conclusion }) }
fn lint(conclusion: &str) -> Value { json!({ "__typename": "CheckRun", "name": "lint", "status": "COMPLETED", "conclusion": conclusion }) }
/// A task whose check `build` failed on GitHub and that waits for you, no rounds left; then its agent gets rounds again.
fn refused_for_build(w: &World) -> (String, String) {
    let id = to_approval(w, "CI fails");
    let head = task(&id).t("prHead");
    w.gh_says(json!({ "origin": origin(w), "view": failed(&head), "log": LOG }));
    finish_line::approve(&id, None, false).unwrap();
    assert_eq!(settle(&id).s("stage"), "approval");
    set_value("review.rounds", &json!(3), &Scope::you()).unwrap();
    (id, head)
}
#[track_caller]
fn asks_again(w: &World, id: &str, names: &str, prompts_before: usize) {
    let t = settle(id);
    assert!(!merged(w), "{}", gh_log(w));
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    let e = finish_line::approve(id, None, false).unwrap_err().msg;
    assert!(e.contains(&format!("checks failed on its pull request: {names}.")) && e.contains("--anyway"), "{e}");
    assert_eq!(pane_prompts(w, id).len(), prompts_before, "you were asked, not the agent");
}

#[test]
fn main_moved_the_new_commits_failed_check_asks_again_and_a_yes_for_it_merges() {
    let w = pr_world(json!({ "review.rounds": 0 }));
    let (id, head) = refused_for_build(&w);
    let before = pane_prompts(&w, &id).len();
    std::fs::write(w.root.join("other.txt"), "main\n").unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main moves"]); git(&w.root, &["push", "-q", "origin", "main"]);
    w.gh_says(json!({ "origin": origin(&w), "view": failed(&head), "newer": [build("FAILURE")], "log": LOG }));
    finish_line::approve(&id, None, true).unwrap();
    asks_again(&w, &id, "build", before);
    assert_ne!(task(&id).t("prHead"), head, "main was merged in");
    finish_line::approve(&id, None, true).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure")); assert!(merged(&w));
}

#[test]
fn main_moved_the_new_commits_checks_are_waited_for() {
    let w = pr_world(json!({ "review.rounds": 0 }));
    let (id, head) = refused_for_build(&w);
    std::fs::write(w.root.join("other.txt"), "main\n").unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main moves"]); git(&w.root, &["push", "-q", "origin", "main"]);
    w.gh_says(json!({ "origin": origin(&w), "view": failed(&head), "newer": rollup(running(&head)) }));
    finish_line::approve(&id, None, true).unwrap();
    waits(&settle(&id), "Waiting for GitHub checks · 0 of 1 passed", "build"); assert!(!merged(&w));
    w.gh_says(json!({ "origin": origin(&w), "view": failed(&head), "newer": [build("SUCCESS")] }));
    poll_prs();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure")); assert!(merged(&w));
}

#[test]
fn another_check_that_failed_since_on_the_same_commit_asks_again() {
    let w = pr_world(json!({ "review.rounds": 0 }));
    let (id, head) = refused_for_build(&w);
    let before = pane_prompts(&w, &id).len();
    let both = |l: &str| { let mut v = failed(&head); v["statusCheckRollup"] = json!([build("FAILURE"), lint(l)]); json!({ "origin": origin(&w), "view": v, "log": LOG }) };
    w.gh_says(both("FAILURE"));
    finish_line::approve(&id, None, true).unwrap();
    asks_again(&w, &id, "build, lint", before);
    // the yes is for both now; one of them passing meanwhile takes nothing from it
    w.gh_says(both("SUCCESS"));
    finish_line::approve(&id, None, true).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure")); assert!(merged(&w));
}

#[test]
fn checks_that_did_not_finish_anyway_merges_without_them_but_not_past_one_that_failed_since() {
    let w = pr_world(json!({ "check.timeout": "10m", "review.rounds": 0 }));
    let id = to_approval(&w, "CI never reports");
    let head = task(&id).t("prHead");
    let before = pane_prompts(&w, &id).len();
    sw::clock::set(Some(sw::clock::now() - 3600000));
    let late = || {
        w.gh_says(json!({ "view": running(&head) }));
        finish_line::approve(&id, None, false).unwrap(); settle(&id);
        sw::clock::advance(11 * 60000); poll_prs();
        assert_eq!(settle(&id).at("failure").s("title"), "GitHub's checks did not finish"); assert!(!merged(&w));
    };
    late();
    w.gh_says(json!({ "view": failed(&head), "log": LOG }));
    finish_line::approve(&id, None, true).unwrap();
    asks_again(&w, &id, "build", before);
    update(&id, |t| { t.put("prFailure", Value::Null); Ok(Change::Write) }).unwrap(); // it was started again on GitHub
    late();
    finish_line::approve(&id, None, true).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure")); assert!(merged(&w));
}
