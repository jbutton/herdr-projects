//! `merge.checks required` where a workflow runs twice on one commit, for the push and for the pull request, so that a
//! required name is listed twice: it has passed only once every run of it is through (land/every_run.rs), in whatever
//! order they end. A run not listed yet is waited for, one that failed stops the merge, and a merge that GitHub refuses
//! while one runs goes on waiting. Another run for the same event still replaces the older one.
use crate::common;
use crate::pull_requests_checks::{merged, none, pr_world, rollup_of, waits, LOG};
use common::*;
use serde_json::{json, Value};
use sw::actions::finish_line;
use sw::housekeeping::poll_prs;
use sw::json::*;
use sw::land::expected::MAYBE_MS;

const FILE: &str = ".github/workflows/check.yml";
const BOTH: &str = "name: Check\non:\n  push:\n    branches: [\"**\"]\n  pull_request:\njobs:\n  check:\n    runs-on: x\n";
const PUSH: u64 = 100;
const PULL: u64 = 101;
const POLICY: &str = "X Pull request o/r#7 is not mergeable: the base branch policy prohibits the merge.";
const ZERO: &str = "Waiting for GitHub checks · 0 of 1 passed";

fn url(run: u64) -> String { format!("https://github.com/o/r/actions/runs/{run}") }
/// The job `name` of the workflow's run `run`: with no conclusion it still runs.
fn job(name: &str, run: u64, conclusion: &str) -> Value {
    json!({ "__typename": "CheckRun", "name": name, "workflowName": "Check", "status": if conclusion.is_empty() { "IN_PROGRESS" } else { "COMPLETED" },
        "conclusion": conclusion, "detailsUrl": format!("{}/job/{}", url(run), run * 10) })
}
fn check(run: u64, conclusion: &str) -> Value { job("check", run, conclusion) }
/// The workflow's run `run` for `event`, as GitHub Actions gives it.
fn run(run: u64, event: &str, conclusion: &str) -> Value { json!([FILE, if conclusion.is_empty() { "in_progress" } else { "completed" }, conclusion, url(run), "Check", event]) }
fn says(head: &str, checks: Value, runs: Value) -> Value { json!({ "view": rollup_of(head, checks), "runs": runs, "required": ["check"], "log": LOG }) }
/// A task whose branch has the workflow, approved while GitHub answers what `answer` makes of its commit.
fn approved(flow: &str, answer: impl Fn(&str) -> Value) -> (World, String, String) {
    let w = pr_world(json!({ "merge.checks": "required", "review.rounds": 0 }));
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n", FILE: flow }, "commit": "v1", "note": "Did v1." }] }));
    let id = to_approval(&w, "Runs twice");
    let head = task(&id).t("prHead");
    w.gh_says(answer(&head));
    finish_line::approve(&id, None, false).unwrap();
    settle(&id);
    (w, id, head)
}
#[track_caller]
fn waiting(w: &World, id: &str) { let t = task(id); assert_eq!(t.s("stage"), "merging", "{} {} {}", t.t("msg"), t.at("failure"), t.at("prFailure")); waits(&t, ZERO, "check"); assert!(!merged(w), "{}", gh_log(w)); }
#[track_caller]
fn landed(w: &World, id: &str) { let t = task(id); assert_eq!(t.s("stage"), "done", "{} {}", t.t("msg"), t.at("failure")); assert!(merged(w)); }
fn look(w: &World, id: &str, answer: Value) { w.gh_says(answer); poll_prs(); settle(id); }
fn both(head: &str, push: &str, pull: &str) -> Value {
    says(head, json!([check(PULL, pull), check(PUSH, push)]), json!([run(PULL, "pull_request", &pull.to_lowercase()), run(PUSH, "push", &push.to_lowercase())]))
}

#[test]
fn one_run_passed_and_the_other_still_going_is_waited_for_whichever_is_the_newer() {
    for (push, pull) in [("", "SUCCESS"), ("SUCCESS", "")] {
        let (w, id, head) = approved(BOTH, |h| both(h, push, pull));
        waiting(&w, &id);
        look(&w, &id, both(&head, push, pull));
        waiting(&w, &id);
        look(&w, &id, both(&head, "SUCCESS", "SUCCESS"));
        landed(&w, &id);
    }
}

#[test]
fn one_run_passed_and_the_other_failed_stops_the_merge_whichever_is_the_newer() {
    for (push, pull) in [("FAILURE", "SUCCESS"), ("SUCCESS", "FAILURE")] {
        let (w, id, _) = approved(BOTH, |h| both(h, push, pull));
        let t = task(&id);
        assert_eq!((t.s("stage"), strings(t.at("prFailure").at("checks"))), ("approval", vec!["check".to_string()]), "{push} {pull}: {}", t.t("msg"));
        assert!(!merged(&w));
    }
}

#[test]
fn a_run_for_the_other_event_not_there_yet_is_waited_for() {
    for (there, event, comes) in [(PUSH, "push", PULL), (PULL, "pull_request", PUSH)] {
        let one = |h: &str| says(h, json!([check(there, "SUCCESS")]), json!([run(there, event, "success")]));
        let (w, id, head) = approved(BOTH, one);
        waiting(&w, &id);
        look(&w, &id, one(&head));
        waiting(&w, &id);
        // it is there, its job not listed yet
        let other = if comes == PULL { "pull_request" } else { "push" };
        look(&w, &id, says(&head, json!([check(there, "SUCCESS")]), json!([run(there, event, "success"), run(comes, other, "")])));
        waiting(&w, &id);
        look(&w, &id, both(&head, "SUCCESS", "SUCCESS"));
        landed(&w, &id);
    }
}

#[test]
fn a_push_run_that_never_starts_is_waited_for_a_short_while_only() {
    let one = |h: &str| says(h, json!([check(PULL, "SUCCESS")]), json!([run(PULL, "pull_request", "success")]));
    let (w, id, head) = approved(BOTH, one);
    waiting(&w, &id);
    sw::clock::advance(MAYBE_MS);
    look(&w, &id, one(&head));
    landed(&w, &id);
}

#[test]
fn a_workflow_that_runs_for_one_event_only_is_waited_for_once() {
    let (w, id, _) = approved("name: Check\non: [pull_request]\njobs: {}\n", |h| says(h, json!([check(PULL, "SUCCESS")]), json!([run(PULL, "pull_request", "success")])));
    landed(&w, &id);
}

#[test]
fn both_runs_still_going_for_an_optional_job_hold_nothing_up() {
    let (w, id, _) = approved(BOTH, |h| says(h, json!([check(PUSH, "SUCCESS"), check(PULL, "SUCCESS"), job("macos", PUSH, ""), job("macos", PULL, "FAILURE")]), json!([run(PUSH, "push", ""), run(PULL, "pull_request", "")])));
    landed(&w, &id);
}

#[test]
fn an_older_run_for_the_same_event_that_was_cancelled_is_still_replaced_by_the_newer() {
    let (w, id, _) = approved("name: Check\non: [pull_request]\njobs: {}\n", |h| says(h, json!([check(PUSH, "CANCELLED"), check(PULL, "SUCCESS")]), json!([run(PUSH, "pull_request", "cancelled"), run(PULL, "pull_request", "success")])));
    landed(&w, &id);
}

#[test]
fn where_github_does_not_say_which_event_a_failed_older_run_was_for_it_is_waited_for() {
    let (w, id, head) = approved(BOTH, |h| { let mut s = both(h, "FAILURE", "SUCCESS"); s["runsDown"] = json!(true); s });
    waiting(&w, &id);
    look(&w, &id, both(&head, "SUCCESS", "SUCCESS"));
    landed(&w, &id);
}

#[test]
fn read_from_actions_every_run_counts_too() {
    let actions = |head: &str, push: &str| {
        let row = |r: u64, c: &str| json!([["check", if c.is_empty() { "in_progress" } else { "completed" }, c, format!("{}/job/{}", url(r), r * 10)]]);
        json!({ "noChecks": true, "view": none(head), "statuses": [], "required": ["check"], "log": LOG, "runs": [run(PULL, "pull_request", "success"), run(PUSH, "push", push)], "jobs": { "100": row(PUSH, push), "101": row(PULL, "success") } })
    };
    let (w, id, head) = approved(BOTH, |h| actions(h, ""));
    waiting(&w, &id);
    look(&w, &id, actions(&head, "success"));
    landed(&w, &id);
}

/// GitHub refuses the merge with `words`, listing both runs as passed before it and `after` once it has.
fn refused(head: &str, words: &str, after: Value) -> Value {
    let mut s = both(head, "SUCCESS", "SUCCESS");
    s["mergeFail"] = json!(words); s["viewRefused"] = rollup_of(head, after);
    s
}

#[test]
fn a_merge_refused_while_a_required_check_runs_goes_on_waiting() {
    // seen in the list read after the refusal, or only in what GitHub says of it
    for (words, push) in [(POLICY, ""), ("GraphQL: Required status check \"check\" is in progress. (mergePullRequest)", "SUCCESS"), ("GraphQL: 1 of 1 required status checks are expected. (mergePullRequest)", "SUCCESS")] {
        let (w, id, head) = approved(BOTH, |h| refused(h, words, json!([check(PULL, "SUCCESS"), check(PUSH, push)])));
        let t = task(&id);
        assert_eq!(t.s("stage"), "merging", "{words}: {} {}", t.t("msg"), t.at("failure"));
        waits(&t, ZERO, "check"); assert!(t.b("autoMerge"));
        look(&w, &id, both(&head, "SUCCESS", "SUCCESS"));
        landed(&w, &id);
    }
}

#[test]
fn a_merge_refused_for_a_running_check_again_and_again_waits_for_check_timeout_at_most() {
    let (_w, id, _) = approved(BOTH, |h| refused(h, "Required status check \"check\" is in progress.", json!([check(PULL, "SUCCESS"), check(PUSH, "SUCCESS")])));
    for _ in 0..2 { sw::clock::advance(60_000); poll_prs(); settle(&id); assert_eq!(task(&id).s("stage"), "merging"); }
    sw::clock::advance(24 * 3600_000);
    poll_prs(); settle(&id);
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("failure").s("title")), ("approval", "GitHub's checks did not finish"));
}

#[test]
fn a_merge_refused_for_another_reason_stops_at_approval() {
    for (words, after) in [(POLICY, "SUCCESS"), ("not mergeable: conflicts", "SUCCESS"), ("Required status check \"check\" is expected.", "FAILURE")] {
        let (_w, id, _) = approved(BOTH, |h| refused(h, words, json!([check(PULL, after), check(PUSH, "SUCCESS")])));
        let t = task(&id);
        assert_eq!((t.s("stage"), t.at("failure").s("title")), ("approval", "Pull request could not merge"), "{words}"); assert!(!t.b("autoMerge"));
    }
}
