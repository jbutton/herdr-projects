//! A task of yours that waits at approval after a board review that passed: under `autopilot.answerYours yes` a wake's
//! turn may `describe` it and `tell` its agent, which sends it back to work with the new description; its next stop
//! goes through the board review again, also when it changed no code (the review it had judged the old description),
//! and it then waits for the human's yes. With `no` both are refused and name the setting. A permission prompt, a
//! review that did not pass, no review at all and a task outside its area stay refused under `yes`, and so does an
//! approve of a task of yours it did not start, also under `autopilot.approve yes`.
use super::{answer_yours, in_wake, verdict};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::{json, Value};
use sw::autopilot::yours::passed_approval;
use sw::json::*;
use sw::store::reviews::{log_review, review_history, review_round};

/// Reviews on, and never sent back by themselves.
fn reviewed_world() -> World { pilot_world_with(json!({ "review.when": "always", "review.rounds": 0 })) }
fn passes() -> Value { json!([{ "verdict": { "meets": true, "text": "Fine.", "findings": [] } }]) }
fn fails() -> Value { json!([{ "verdict": { "meets": false, "text": "No.", "findings": [{ "id": "F1", "severity": "critical", "subject": "It says v1", "where": "f.txt", "proof": "read it" }] } }]) }
/// What the task's agent and its reviewer do next; the coordinator's own steps kept.
fn agents(w: &World, worker: Value, reviewer: Value) { let mut sc = w.fake.script.borrow().clone(); sc["worker"] = worker; sc["reviewer"] = reviewer; w.script(sc); }
/// A task of yours, its work done and reviewed by this reviewer: it waits at approval.
fn yours_reviewed(w: &World, title: &str, reviewer: Value) -> String {
    agents(w, json!([step(1)]), reviewer);
    let id = w.add(title);
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    id
}
/// Its next review ends with an error instead of a verdict, as the board saves one that timed out (tests/autopilot/reviewed.rs).
fn review_times_out(id: &str) {
    let mut t = task(id);
    let round = review_round(&t) + 1;
    t.put("reviewRound", round);
    log_review(&mut t, &json!({ "error": "review timed out after 40m (review.timeout)" }));
    sw::store::tasks::set(id, json!({ "reviewRound": round, "reviews": t.at("reviews"), "review": null, "stage": "failed", "msg": "Review failed: review timed out" })).unwrap();
}
fn rounds(t: &Obj) -> Vec<i64> { review_history(t).iter().map(|e| e.i("round")).collect() }
/// What the board says to `describe` and to `tell` of this task, in this turn.
fn verdicts(id: &str) -> [String; 2] { [verdict(&["describe", id, "Make f say v2."]), verdict(&["tell", id, "Make f say v2."])] }

#[test]
fn with_yes_a_wake_sends_your_task_back_from_approval_and_its_next_stop_is_reviewed_again() {
    let w = reviewed_world();
    let id = yours_reviewed(&w, "Make f", passes());
    assert!(passed_approval(&task(&id)), "{}", task(&id).at("review"));
    let pane = task(&id).at("link").t("pane");
    let co = in_wake(&w, &["--autopilot.approve", "yes"]);
    // `no`: both refused, and the refusal names the setting
    for (c, r) in ["describe", "tell"].iter().zip(verdicts(&id)) {
        assert!(r.starts_with(&format!("Refused in an autopilot wake: {c} {id}.")) && r.contains("autopilot.answerYours yes would allow it"), "{r}");
    }
    answer_yours(&w, &co, "yes");
    assert!(ok(&["autopilot", "show", "--project", "proj"]).contains("May touch: its own tasks, and answers the questions of your tasks or sends back one that passed review, and moves on a stuck one\n"));
    // never its yes for a task of yours it did not start, also under autopilot.approve yes
    assert!(refused(&["approve", &id]).contains("It may say yes only for a task it may look after"));
    minutes(1); // a description is new to its agent when it changed after the agent started
    assert!(ok(&["describe", &id, "Make f say v2."]).contains("updated (description)"));
    agents(&w, json!([step(2)]), passes());
    ok(&["tell", &id, "Make it v2, as its description now says."]);
    // back to work: its agent has the new description first, then the words
    assert_eq!(task(&id).s("stage"), "working");
    let sent = prompts(&w, &pane).last().cloned().unwrap_or_default();
    assert!(sent.contains("Make f say v2.") && sent.ends_with("Make it v2, as its description now says."), "{sent}");
    // at work it is at approval no more: nothing more opens to it
    assert!(refused(&["tell", &id, "And the tests."]).ends_with("to send it back to work; never at a permission prompt."));
    assert!(refused(&["approve", &id]).contains("It may say yes only for a task it may look after"));
    in_pane(&w, "");
    // its turn ends with the change: the board reviews it again at once (no chat waits), and it waits for the human's yes
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(rounds(&t), vec![1, 2], "reviewed again");
    assert_eq!(t.s("reviewedHead"), git(std::path::Path::new(t.s("worktree")), &["rev-parse", "HEAD"]), "the new work is what was reviewed");
    assert!(passed_approval(&t) && !t.b("mergedAt"), "not merged: the yes is the human's");
    // `details`: both, as autopilot's
    let d = sw::actions::finish_line::details(&id).unwrap();
    assert_eq!(d.at("sentByAutopilot").as_array().unwrap().iter().map(|e| e.t("sent")).collect::<Vec<_>>(), vec!["describe", "tell"]);
}

#[test]
fn a_task_sent_back_whose_turn_changes_no_code_is_reviewed_again_against_its_new_description() {
    let w = reviewed_world();
    let id = yours_reviewed(&w, "Make f", passes());
    let co = in_wake(&w, &[]);
    answer_yours(&w, &co, "yes");
    minutes(1);
    ok(&["describe", &id, "Make f say v2, and add a test."]);
    // its agent changes nothing; the reviewer judges the work against the new description
    agents(&w, json!([{ "note": "f says v1; I left it." }]), fails());
    let head = task(&id).t("reviewedHead");
    ok(&["tell", &id, "Make it v2, as its description now says."]);
    in_pane(&w, "");
    let t = settle(&id);
    assert_eq!(t.t("reviewedHead"), head, "no code changed");
    // not put back under the review it had: that one judged the old description
    assert_eq!(rounds(&t), vec![1, 2], "reviewed again: {}", t.s("msg"));
    assert_eq!((t.s("stage"), t.at("review").b("meets"), passed_approval(&t)), ("approval", false, false), "{}", t.s("msg"));
    // and a review that did not pass is no task to send back
    in_pane(&w, &pane_of(&co));
    assert!(verdict(&["tell", &id, "Try again."]).ends_with("never at a permission prompt."));
    in_pane(&w, "");
}

#[test]
fn with_yes_a_permission_prompt_a_review_that_did_not_pass_and_a_task_outside_its_area_stay_refused() {
    let w = reviewed_world();
    let failed = yours_reviewed(&w, "Failed review", fails());
    assert!(!passed_approval(&task(&failed)), "{}", task(&failed).at("review"));
    let passed = yours_reviewed(&w, "Passed review", passes());
    let asks = w.add("Asks");
    sw::store::tasks::set(&asks, json!({ "stage": "asks", "kind": "permission", "msg": "Allow rm -rf build?" })).unwrap();
    // your task in another repo, at approval after a review that passed: not its area
    let other = w.base.join("other"); std::fs::create_dir_all(&other).unwrap(); git(&other, &["init", "-q", "-b", "main"]); sw::store::repos::repo_of(&other).unwrap();
    let far = sw::actions::filing::add(&other, "Elsewhere", Default::default()).unwrap().t("id");
    let p = task(&passed);
    sw::store::tasks::set(&far, json!({ "stage": "approval", "kind": "permission", "msg": "Ready to merge", "review": p.at("review"), "reviews": p.at("reviews"), "reviewRound": p.at("reviewRound") })).unwrap();
    assert!(passed_approval(&task(&far)));
    let co = in_wake(&w, &["--autopilot.approve", "yes"]);
    answer_yours(&w, &co, "yes");
    for id in [&failed, &asks] {
        for r in verdicts(id) { assert!(r.ends_with("to send it back to work; never at a permission prompt.") && !r.contains("answerYours"), "{id}: {r}"); }
    }
    let [d, t] = verdicts(&far);
    assert!(d.contains("It may describe only the tasks it added.") && t.contains("It may only talk to the agents of tasks it may look after."), "{d} / {t}");
    // the one that passed review in its area: describe and tell, never approve
    assert_eq!(verdicts(&passed), ["ok", "ok"]);
    assert!(verdict(&["approve", &passed]).contains("It may say yes only for a task it may look after"));
    // the setting back to `no`: refused as before
    answer_yours(&w, &co, "no");
    for r in verdicts(&passed) { assert!(r.contains("autopilot.answerYours yes would allow it"), "{r}"); }
    in_pane(&w, "");
}

#[test]
fn a_task_of_yours_it_started_under_scope_all_names_answer_yours_when_its_tell_at_approval_is_refused() {
    let w = reviewed_world();
    let id = yours_reviewed(&w, "Started by it", passes());
    let co = in_wake(&w, &["--autopilot.scope", "all", "--autopilot.approve", "yes"]);
    // as a wake under `autopilot.scope all` that started it: one it looks after
    sw::autopilot::record::change(&co, |ap, _| { sw::autopilot::record::own_task(ap, &id, "started", sw::clock::now()); sw::autopilot::record::with_task(ap, &id, |r| { r.put("started", true); }); true }).unwrap();
    // `no`: the tell and the describe both name the setting that would allow them
    for (c, r) in ["describe", "tell"].iter().zip(verdicts(&id)) {
        assert!(r.starts_with(&format!("Refused in an autopilot wake: {c} {id}.")) && r.contains("autopilot.answerYours yes would allow it"), "{r}");
    }
    // one it looks after: under autopilot.approve yes the yes is its to give, and the refusal says nothing else
    let tell = verdict(&["tell", &id, "Make f say v2."]);
    assert_eq!(tell, format!("Refused in an autopilot wake: tell {id}. It may only answer an agent that waits with a question, never a permission prompt. To send a task of the human's back to work while it waits at approval after a review that passed, autopilot.answerYours yes would allow it."));
    assert_eq!(verdict(&["approve", &id]), "ok");
    answer_yours(&w, &co, "yes");
    assert_eq!(verdicts(&id), ["ok", "ok"]);
    in_pane(&w, "");
}

#[test]
fn autopilot_show_lists_a_task_added_in_the_humans_turn_that_passed_review_as_one_it_may_send_back_under_yes() {
    let w = reviewed_world();
    let passed = yours_reviewed(&w, "Passed review", passes());
    let failed = yours_reviewed(&w, "Review timed out", passes());
    review_times_out(&failed);
    // both added by this coordinator in a turn of the human's
    for id in [&passed, &failed] { sw::store::tasks::set(id, json!({ "coordinator": "project:proj" })).unwrap(); }
    let co = in_wake(&w, &[]);
    let line = |show: &str, start: &str| show.lines().find(|l| l.starts_with(start)).map(str::to_string).unwrap_or_default();
    let ended = "Review ended, added in the human's turn (read it and tell the human; not yours to act on):";
    let back = "Review passed, added in the human's turn (autopilot.answerYours yes:";
    // `no`: neither is its to act on
    let show = ok(&["autopilot", "show", "--project", "proj"]);
    assert!(line(&show, ended).contains(&short(&passed)) && line(&show, ended).contains(&short(&failed)) && line(&show, back).is_empty(), "{show}");
    // `yes`: the one that passed is its to send back, and only that one; the one that timed out stays news
    answer_yours(&w, &co, "yes");
    let show = ok(&["autopilot", "show", "--project", "proj"]);
    assert!(line(&show, back).contains(&short(&passed)) && !line(&show, back).contains(&short(&failed)), "{show}");
    assert!(line(&show, ended).contains(&short(&failed)) && !line(&show, ended).contains(&short(&passed)), "{show}");
    in_pane(&w, "");
}
