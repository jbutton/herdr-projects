//! A workflow disabled on GitHub never starts, so a merge does not wait for its run (land/expected.rs): the ones still
//! on are waited for as before, with all of them disabled nothing is, and where GitHub does not say, every one is. A
//! run it already has on the commit still counts.
use crate::common;
use crate::pull_requests_checks::{merged, none, passed, pr_world, waits};
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line;
use sw::housekeeping::poll_prs;
use sw::json::*;

const CI: &str = ".github/workflows/ci.yml";
const NIGHTLY: &str = ".github/workflows/nightly.yml";
fn flow(name: &str) -> String { format!("name: {name}\non: [pull_request]\njobs:\n  build:\n    runs-on: x\n") }
/// A run of the workflow `path` on the commit.
fn run(path: &str, status: &str, conclusion: &str) -> Value { json!([path, status, conclusion, "https://github.com/o/r/actions/runs/5"]) }
/// A task whose branch has both workflows, approved while GitHub lists no check and answers `says`: the task and its commit.
fn approved(w: &World, says: Value) -> (String, String) {
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n", CI: flow("CI"), NIGHTLY: flow("Nightly") }, "commit": "v1", "note": "Did v1." }] }));
    let id = to_approval(w, "Two workflows");
    let head = task(&id).t("prHead");
    gh_says(w, &head, says);
    finish_line::approve(&id, None, false).unwrap();
    settle(&id);
    (id, head)
}
fn gh_says(w: &World, head: &str, mut says: Value) { says["view"] = none(head); w.gh_says(says); }
/// CI's run is through: GitHub lists its job, passed.
fn ci_passed(w: &World, head: &str, states: &Value) { w.gh_says(json!({ "workflows": states, "runs": [run(CI, "completed", "success")], "view": passed(head) })); }

#[test]
fn a_disabled_workflow_is_not_waited_for_and_an_active_one_still_is() {
    let w = pr_world(json!({}));
    let states = json!([[CI, "active"], [NIGHTLY, "disabled_manually"]]);
    let (id, head) = approved(&w, json!({ "workflows": states }));
    waits(&task(&id), "Waiting for GitHub checks · 0 of 1 passed", "CI"); assert!(!merged(&w));
    ci_passed(&w, &head, &states);
    poll_prs();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.t("msg"), t.at("failure")); assert!(merged(&w), "{}", gh_log(&w));
}

#[test]
fn with_every_workflow_disabled_nothing_is_waited_for() {
    let w = pr_world(json!({}));
    let (id, _) = approved(&w, json!({ "workflows": [[CI, "disabled_inactivity"], [NIGHTLY, "disabled_manually"]] }));
    let t = task(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.t("msg"), t.at("failure")); assert!(merged(&w), "{}", gh_log(&w));
}

#[test]
fn a_workflow_disabled_while_the_merge_waits_for_it_is_waited_for_no_longer() {
    let w = pr_world(json!({}));
    let (id, head) = approved(&w, json!({ "workflows": [[CI, "active"], [NIGHTLY, "active"]] }));
    waits(&task(&id), "Waiting for GitHub checks · 0 of 2 passed", "CI, Nightly"); assert!(!merged(&w));
    gh_says(&w, &head, json!({ "workflows": [[CI, "disabled_manually"], [NIGHTLY, "disabled_manually"]] }));
    sw::clock::advance(sw::land::expected::MAYBE_MS);
    poll_prs();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{} {}", t.t("msg"), t.at("failure")); assert!(merged(&w));
}

#[test]
fn where_github_does_not_say_which_are_disabled_every_workflow_is_waited_for() {
    let w = pr_world(json!({}));
    let (id, _) = approved(&w, json!({ "workflowsFail": true }));
    waits(&task(&id), "Waiting for GitHub checks · 0 of 2 passed", "CI, Nightly"); assert!(!merged(&w));
    assert!(gh_log(&w).contains("/actions/workflows"), "asked: {}", gh_log(&w));
}

#[test]
fn a_run_a_disabled_workflow_already_has_on_the_commit_is_waited_for_and_so_is_one_not_known_to_be_missing() {
    let w = pr_world(json!({}));
    let states = json!([[CI, "disabled_manually"], [NIGHTLY, "disabled_manually"]]);
    let (id, head) = approved(&w, json!({ "workflows": states, "runs": [run(CI, "in_progress", "")] }));
    waits(&task(&id), "Waiting for GitHub checks · 0 of 1 passed", "CI"); assert!(!merged(&w));
    // GitHub does not give the commit's runs: one may still be going
    gh_says(&w, &head, json!({ "workflows": states, "actionsFail": true }));
    poll_prs(); settle(&id);
    assert_eq!(task(&id).s("stage"), "merging"); assert!(!merged(&w));
    ci_passed(&w, &head, &states);
    poll_prs();
    assert_eq!(settle(&id).s("stage"), "done"); assert!(merged(&w));
}
