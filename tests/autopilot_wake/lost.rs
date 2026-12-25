//! A wake typed in while the coordinator's program was still starting is lost: its words never reach the conversation.
//! Your message right after it starts a turn, which is yours, and the wake's reasons wait for the next one. A wake that
//! is only not saved yet, with nothing of yours after it, is still a wake.
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use sw::coordinator::co::Co;
use sw::json::*;

/// A wake its program swallowed, with no message of yours after it: sent again, unless it arrived or nobody can say.
mod never_arrived;

const RESTART: [&str; 4] = ["coordinator", "restart", "--project", "proj"];
/// On, its first wake answered; then a task of yours wakes it, that wake is lost, and `text` starts the turn instead.
fn lost_wake(w: &World, text: &str) -> (Co, String) {
    let co = proj(w);
    w.script(json!({ "coordinator": [{ "said": "Hello." }] }));
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "1m"]);
    tick(w); tick(w);
    let id = w.add("One");
    let pane = pane_of(&co);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["instead"] = json!(text); } } });
    w.script(json!({ "coordinator": [{ "status": "working" }] }));
    minutes(2); tick(w);
    let lost: Vec<Value> = w.state().arr("panes").iter().find(|p| p.s("pane_id") == pane).unwrap().at("agent").arr("lost").to_vec();
    assert_eq!(lost, vec![json!(format!("Autopilot: {} was added", short(&id)))]);
    in_pane(w, &pane);
    (co, id)
}
/// Your message as Claude Code saves it.
fn saved(co: &Co, text: &str) {
    let c = sw::coordinator::state::get(co).unwrap();
    let file = sw::agents::talk::file_of("claude", c.so("transcript").map(std::path::Path::new), c.s("session"), &sw::coordinator::state::home(co)).unwrap();
    let row = json!({ "type": "user", "timestamp": sw::clock::iso(sw::clock::now()), "promptSource": "typed", "origin": { "kind": "human" }, "message": { "role": "user", "content": text } });
    writeln!(std::fs::OpenOptions::new().append(true).open(file).unwrap(), "{row}").unwrap();
}

#[test]
fn your_message_after_a_lost_wake_is_your_turn_and_the_wake_goes_in_again_later() {
    let w = pilot_world();
    let (co, id) = lost_wake(&w, "restart yourself");
    saved(&co, "restart yourself");
    assert!(!sw::autopilot::turn::autopilot_turn(&co), "{:?}", record(&co));
    ok(&["set", "autopilot.wakesPerDay", "30", "--project-coordinator", "proj"]);
    in_pane(&w, "");
    // no wake went in: it is not counted, and its reason waits for the next one
    let ap = record(&co);
    assert_eq!((ap.i("woke"), ap.arr("wakes").len()), (1, 1), "{ap:?}");
    assert!(ap.arr("pending").iter().any(|r| r.s("task") == id), "{ap:?}");
    end_turn(&w, &co); tick(&w);
    minutes(2); tick(&w);
    assert_eq!(prompts_of(&w, &co).last().unwrap(), &format!("Autopilot: {} was added", short(&id)));
    assert_eq!(record(&co).i("woke"), 2);
}

#[test]
fn a_wake_not_in_the_conversation_yet_stays_a_wake_until_a_message_of_yours_is() {
    let w = pilot_world();
    let (co, _) = lost_wake(&w, "whatever runs now");
    assert!(sw::autopilot::turn::autopilot_turn(&co), "nothing says yet that the wake was lost");
    assert!(refused(&RESTART).contains("Refused in an autopilot wake"));
    // words that pass for a wake are never yours
    saved(&co, "Autopilot: X finished");
    assert!(refused(&RESTART).contains("Refused in an autopilot wake"));
    in_pane(&w, "");
}
