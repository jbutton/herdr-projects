//! The gap after a turn, however it was started: typed straight into the coordinator's terminal or sent through the
//! board. A reason that comes right after it waits for `autopilot.gap` and goes out with the others as one wake; so
//! does a wake that still waited in the queue when that turn began. Turning autopilot on wakes it at once all the same.
use super::on_and_quiet;
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::coordinator::co::Co;
use sw::json::*;

const QUIET: [&str; 4] = ["--autopilot.every", "none", "--autopilot.gap", "10m"];

/// A turn typed straight into its terminal, seen going and seen to end.
fn typed_turn(w: &World, co: &Co) { busy(w, co); tick(w); end_turn(w, co); tick(w); }
fn finish(id: &str) { sw::store::tasks::set(id, json!({ "stage": "done" })).unwrap(); }
/// Two tasks finish within the gap of a turn that just ended (`n` prompts so far): one wake for both, after the gap.
fn waits_for_the_gap(w: &World, co: &Co, a: &str, b: &str) {
    let n = prompts_of(w, co).len();
    minutes(1); finish(a); tick(w);
    assert_eq!(prompts_of(w, co).len(), n, "a minute after the turn: {:?}", prompts_of(w, co));
    minutes(5); finish(b); tick(w);
    minutes(3); tick(w);
    assert_eq!(prompts_of(w, co).len(), n, "still within the gap");
    minutes(2); tick(w); tick(w);
    assert_eq!(prompts_of(w, co).len(), n + 1, "one wake");
    assert_eq!(prompts_of(w, co).last().unwrap(), &format!("Autopilot: {} finished, {} finished", short(a), short(b)));
}
/// On and quiet, with two tasks of yours it was told of, and long past the gap.
fn long_quiet(w: &World) -> (Co, String, String) {
    let co = proj(w);
    let (a, b) = (w.add("One"), w.add("Two"));
    on_and_quiet(w, &co, &QUIET);
    minutes(60); tick(w);
    assert_eq!(prompts_of(w, &co).len(), 1, "{:?}", prompts_of(w, &co));
    (co, a, b)
}

#[test]
fn after_a_turn_typed_in_its_terminal_a_wake_waits_for_the_gap() {
    let w = pilot_world();
    let (co, a, b) = long_quiet(&w);
    typed_turn(&w, &co);
    waits_for_the_gap(&w, &co, &a, &b);
}

#[test]
fn after_a_turn_typed_in_its_terminal_that_nothing_saw_going_a_wake_waits_for_the_gap() {
    let w = pilot_world();
    let (co, a, b) = long_quiet(&w);
    end_turn(&w, &co); tick(&w);
    waits_for_the_gap(&w, &co, &a, &b);
}

#[test]
fn a_turn_going_since_before_the_first_look_counts_when_it_ends() {
    let w = pilot_world();
    let co = proj(&w);
    let (a, b) = (w.add("One"), w.add("Two"));
    w.script(json!({ "coordinator": [{ "status": "working" }] }));
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", QUIET[0], QUIET[1], QUIET[2], QUIET[3]]);
    tick(&w); minutes(16); tick(&w); // its wake's turn goes on and on: unanswered
    minutes(30); tick(&w);
    end_turn(&w, &co); tick(&w);
    waits_for_the_gap(&w, &co, &a, &b);
}

#[test]
fn after_a_turn_sent_through_the_board_a_wake_waits_for_the_gap() {
    let w = pilot_world();
    let (co, a, b) = long_quiet(&w);
    sw::coordinator::requests::send(&w.root, "how is it going?", false, "", &co).unwrap(); drain(); tick(&w);
    assert_eq!(prompts_of(&w, &co).last().unwrap(), "how is it going?");
    waits_for_the_gap(&w, &co, &a, &b);
}

#[test]
fn a_wake_still_in_the_queue_when_you_send_what_you_typed_waits_for_the_gap_after_that_turn() {
    let w = pilot_world();
    let (co, a, b) = long_quiet(&w);
    let pane = pane_of(&co);
    let line = "─".repeat(56);
    let shows = |words: &str| w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["screen"] = json!(format!("{line}\n❯\u{a0}{words}\n{line}\n")); } } });
    // you are typing: the wake is held in the queue
    shows("observe"); finish(&a); tick(&w);
    let queued = || sw::coordinator::state::get(&co).unwrap().arr("queue").len();
    assert_eq!((queued(), prompts_of(&w, &co).len()), (1, 1));
    // you send it: the wake does not go into that turn, nor right after it
    shows(""); busy(&w, &co); sw::clock::advance(4000); tick(&w);
    assert_eq!((queued(), prompts_of(&w, &co).len()), (0, 1), "{:?}", prompts_of(&w, &co));
    end_turn(&w, &co); tick(&w); sw::clock::advance(4000); tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), 1);
    waits_for_the_gap(&w, &co, &a, &b);
}

#[test]
fn turning_on_right_after_a_turn_typed_in_its_terminal_wakes_it_at_once() {
    let w = pilot_world();
    let (co, _, _) = long_quiet(&w);
    typed_turn(&w, &co);
    ok(&["autopilot", "off", "--project", "proj"]);
    ok(&["autopilot", "on", "--project", "proj", QUIET[2], QUIET[3]]);
    tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), 2);
    assert_eq!(prompts_of(&w, &co).last().unwrap(), "Autopilot: Turned on");
}
