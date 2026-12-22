//! `merge.checks required`: a merge waits only for the checks that the branch it merges into requires, and only those
//! can stop it (land/checks.rs). An optional one may run or fail; with nothing required, or where GitHub cannot say,
//! every check counts, as with `github`.
use crate::common;
use crate::pull_requests_checks::{merged, none, pane_prompts, pr_world, rollup_of, waits, LOG};
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line;
use sw::housekeeping::poll_prs;
use sw::json::*;
use sw::store::settings::{change::set_value, lookup::Scope};

const RUN: &str = "https://github.com/o/r/actions/runs/5";
/// A check as GitHub lists it: with no conclusion it still runs.
fn check(name: &str, conclusion: &str) -> Value {
    json!({ "__typename": "CheckRun", "name": name, "status": if conclusion.is_empty() { "IN_PROGRESS" } else { "COMPLETED" }, "conclusion": conclusion })
}
fn world() -> World { pr_world(json!({ "merge.checks": "required", "review.rounds": 0 })) }
/// GitHub lists `checks`, and the branch requires `build`.
fn lists(w: &World, head: &str, checks: Value) { w.gh_says(json!({ "view": rollup_of(head, checks), "required": ["build"], "log": LOG })); }
/// A task approved while GitHub answers what `says` makes of its commit: its id and its commit.
fn approved(w: &World, says: impl Fn(&str) -> Value) -> (String, String) {
    let id = to_approval(w, "Required only");
    let head = task(&id).t("prHead");
    w.gh_says(says(&head));
    finish_line::approve(&id, None, false).unwrap();
    settle(&id);
    (id, head)
}
fn with(checks: Value) -> impl Fn(&str) -> Value { move |head| json!({ "view": rollup_of(head, checks.clone()), "required": ["build"], "log": LOG }) }
#[track_caller]
fn landed(w: &World, id: &str) { let t = task(id); assert_eq!(t.s("stage"), "done", "{} {}", t.t("msg"), t.at("failure")); assert!(merged(w), "{}", gh_log(w)); }

#[test]
fn with_the_required_checks_passed_an_optional_one_that_runs_or_failed_does_not_hold_the_merge() {
    for optional in ["", "FAILURE"] {
        let w = world();
        let (id, _) = approved(&w, with(json!([check("build", "SUCCESS"), check("slow", optional)])));
        landed(&w, &id);
        assert!(task(&id).at("prFailure").is_null());
    }
}

#[test]
fn a_required_check_still_running_is_waited_for_and_the_optional_ones_are_not_counted() {
    let w = world();
    let (id, head) = approved(&w, with(json!([check("build", ""), check("slow", ""), check("lint", "FAILURE")])));
    waits(&task(&id), "Waiting for GitHub checks · 0 of 1 passed", "build");
    poll_prs(); settle(&id);
    waits(&task(&id), "Waiting for GitHub checks · 0 of 1 passed", "build"); assert!(!merged(&w));
    lists(&w, &head, json!([check("build", "SUCCESS"), check("slow", ""), check("lint", "FAILURE")]));
    poll_prs(); settle(&id);
    landed(&w, &id);
}

#[test]
fn a_required_check_not_listed_yet_is_waited_for() {
    let w = world();
    let (id, head) = approved(&w, with(json!([check("slow", "SUCCESS")])));
    waits(&task(&id), "Waiting for GitHub checks · 0 of 1 passed", "build");
    poll_prs(); settle(&id);
    assert_eq!(task(&id).s("stage"), "merging"); assert!(!merged(&w));
    lists(&w, &head, json!([check("slow", ""), check("build", "SUCCESS")]));
    poll_prs(); settle(&id);
    landed(&w, &id);
}

#[test]
fn a_required_check_that_failed_stops_the_merge_and_only_it_is_named() {
    let w = world();
    let (id, _) = approved(&w, with(json!([check("build", "FAILURE"), check("lint", "FAILURE")])));
    let t = task(&id);
    assert_eq!(t.s("stage"), "approval"); assert!(!merged(&w));
    assert_eq!(strings(t.at("prFailure").at("checks")), vec!["build".to_string()]);
}

#[test]
fn a_workflow_that_is_not_required_is_not_waited_for() {
    let w = world();
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n", ".github/workflows/slow.yml": "name: Slow\non: [pull_request]\njobs:\n  slow:\n    runs-on: x\n" }, "commit": "v1", "note": "Did v1." }] }));
    let (id, _) = approved(&w, with(json!([check("build", "SUCCESS")])));
    landed(&w, &id);
}

#[test]
fn with_nothing_required_or_where_github_cannot_say_every_check_counts() {
    for more in [json!({}), json!({ "required": ["build"], "requiredFail": true })] {
        let says = |head: &str, slow: &str| { let mut s = more.clone(); s["view"] = rollup_of(head, json!([check("build", "SUCCESS"), check("slow", slow)])); s["log"] = json!(LOG); s };
        let w = world();
        let (id, head) = approved(&w, |head| says(head, ""));
        waits(&task(&id), "Waiting for GitHub checks · 1 of 2 passed", "slow"); assert!(!merged(&w));
        w.gh_says(says(&head, "FAILURE"));
        poll_prs();
        let t = settle(&id);
        assert_eq!(strings(t.at("prFailure").at("checks")), vec!["slow".to_string()]); assert!(!merged(&w));
    }
    // no checks at all: merges, as with `github`
    let w = world();
    let (id, _) = approved(&w, |head| json!({ "view": none(head) }));
    landed(&w, &id);
}

#[test]
fn checks_required_by_a_ruleset_alone_or_by_classic_protection_alone_are_the_only_ones_that_count() {
    for by in ["ruleset", "classic"] {
        let w = world();
        let (id, _) = approved(&w, |head| { let mut s = with(json!([check("build", "SUCCESS"), check("slow", ""), check("lint", "FAILURE")]))(head); s["requiredBy"] = json!(by); s });
        landed(&w, &id);
    }
}

#[test]
fn set_while_the_merge_waits_for_an_optional_check_it_waits_for_it_no_longer_even_gone_from_the_list() {
    let w = pr_world(json!({}));
    let (id, head) = approved(&w, with(json!([check("build", "SUCCESS"), check("slow", "")])));
    waits(&task(&id), "Waiting for GitHub checks · 1 of 2 passed", "slow");
    set_value("merge.checks", &json!("required"), &Scope::task(&task(&id))).unwrap();
    lists(&w, &head, json!([check("build", "SUCCESS")]));
    poll_prs(); settle(&id);
    landed(&w, &id);
}

#[test]
fn a_failed_optional_check_does_not_wake_the_agent_and_a_failed_required_one_does() {
    let w = pr_world(json!({ "merge.checks": "required" }));
    let id = to_approval(&w, "Watched");
    let head = task(&id).t("prHead");
    let before = pane_prompts(&w, &id).len();
    lists(&w, &head, json!([check("build", "SUCCESS"), check("lint", "FAILURE")]));
    poll_prs();
    let t = settle(&id);
    assert_eq!((t.s("prState"), t.s("stage")), ("passing", "approval")); assert!(t.at("prFailure").is_null());
    assert_eq!(pane_prompts(&w, &id).len(), before);
    lists(&w, &head, json!([check("build", "FAILURE"), check("lint", "SUCCESS")]));
    poll_prs(); settle(&id);
    assert!(pane_prompts(&w, &id).len() > before);
}

#[test]
fn a_merge_github_refuses_is_not_said_to_wait_for_an_optional_check() {
    let w = world();
    let (id, _) = approved(&w, |head| { let mut s = with(json!([check("build", "SUCCESS"), check("slow", "")]))(head); s["mergeFail"] = json!("not mergeable: conflicts"); s });
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("failure").s("title")), ("approval", "Pull request could not merge")); assert!(!t.b("autoMerge"));
}

/// What a fine-grained token reads: one workflow run and its jobs, the optional ones among them.
fn actions(head: &str, run: (&str, &str), jobs: &[(&str, &str)]) -> Value {
    let jobs: Vec<Value> = jobs.iter().enumerate().map(|(i, (n, c))| json!([n, if c.is_empty() { "in_progress" } else { "completed" }, c, format!("{RUN}/job/{i}")])).collect();
    json!({ "noChecks": true, "view": none(head), "runs": [[".github/workflows/ci.yml", run.0, run.1, RUN]], "jobs": { "5": jobs }, "required": ["build"], "log": LOG })
}

#[test]
fn read_from_actions_the_required_job_decides_not_its_run_that_goes_on_for_an_optional_one() {
    let w = world();
    let (id, _) = approved(&w, |head| actions(head, ("in_progress", ""), &[("build", "success"), ("slow", "")]));
    landed(&w, &id);
}

#[test]
fn read_from_actions_a_required_job_not_found_is_waited_for_while_anything_still_runs() {
    let w = world();
    let (id, head) = approved(&w, |head| actions(head, ("in_progress", ""), &[("slow", ""), ("lint", "failure")]));
    let t = task(&id);
    assert_eq!(t.s("stage"), "merging", "{} {}", t.t("msg"), t.at("failure")); assert!(!merged(&w));
    assert!(strings(t.at("checksWait").at("flows")).contains(&"build".to_string()), "{}", t.at("checksWait"));
    poll_prs(); settle(&id);
    assert_eq!(task(&id).s("stage"), "merging"); assert!(!merged(&w));
    w.gh_says(actions(&head, ("in_progress", ""), &[("slow", ""), ("lint", "failure"), ("build", "success")]));
    poll_prs(); settle(&id);
    landed(&w, &id);
}

#[test]
fn read_from_actions_a_required_check_not_among_those_that_are_through_is_named_on_the_task() {
    let w = world();
    let (id, _) = approved(&w, |head| actions(head, ("completed", "failure"), &[("lint", "failure")]));
    landed(&w, &id);
    assert!(task(&id).s("msg").contains("the required check build"), "{}", task(&id).s("msg"));
}
