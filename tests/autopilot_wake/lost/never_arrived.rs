//! A wake typed into a program that never takes it, with no message of yours after it: 15 minutes on it counts as never
//! sent and goes in again after the gap. One that is in the conversation, or that nothing can be said of, never does.
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use sw::coordinator::co::Co;
use sw::json::*;

/// One field of its agent in the fake herdr.
fn agent(w: &World, co: &Co, key: &str, v: Value) {
    let pane = pane_of(co);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"][key] = v.clone(); } } });
}
fn agent_now(w: &World, co: &Co) -> Value { w.state().arr("panes").iter().find(|p| p.s("pane_id") == pane_of(co)).unwrap().at("agent").clone() }
fn lost(w: &World, co: &Co) -> Vec<String> { agent_now(w, co).arr("lost").iter().map(text).collect() }
/// Its saved conversation.
fn file(co: &Co) -> PathBuf {
    let c = sw::coordinator::state::get(co).unwrap();
    sw::agents::talk::file_of("claude", None, c.s("session"), &sw::coordinator::state::home(co)).unwrap()
}
/// A message to it, as Claude Code saves it.
fn line(text: &str, typed: bool) -> String { json!({ "type": "user", "timestamp": sw::clock::iso(sw::clock::now()), "promptSource": if typed { "typed" } else { "system" }, "origin": { "kind": if typed { "human" } else { "task-notification" } }, "message": { "role": "user", "content": text } }).to_string() }
fn save(file: &PathBuf, line: &str) { writeln!(std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap(), "{line}").unwrap(); }
/// The same in another conversation of its folder, written now.
fn save_beside(co: &Co, line: &str) {
    let other = file(co).with_file_name("11111111-2222-4333-8444-555555555555.jsonl");
    save(&other, line);
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_millis(sw::clock::now() as u64);
    std::fs::File::options().write(true).open(&other).unwrap().set_modified(at).unwrap();
}
/// On, its first wake answered and saved: a quiet coordinator with a gap of 10 minutes and no timer.
fn quiet(w: &World) -> Co {
    let co = proj(w);
    unsafe { std::env::set_var("HERDR_PROJECTS_SUBMIT_MS", "0") }; // its enters again at once: the clock stands still
    w.script(json!({ "coordinator": [{ "said": "Hello." }] }));
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "10m"]);
    tick(w); tick(w);
    assert_eq!((prompts_of(w, &co).len(), record(&co).i("woke")), (1, 1));
    minutes(11);
    co
}
/// Then a task of yours wakes it, and a dialog of its program swallows that wake.
fn swallowed(w: &World) -> (Co, String) {
    let co = quiet(w);
    let id = w.add("One");
    agent(w, &co, "swallows", json!(true)); tick(w);
    assert_eq!(lost(w, &co), vec![added(&[&id])]);
    assert_eq!(record(&co).i("woke"), 2);
    (co, id)
}
fn added(ids: &[&String]) -> String { format!("Autopilot: {}", ids.iter().map(|i| format!("{} was added", short(i))).collect::<Vec<_>>().join(", ")) }
/// Nothing goes in any more, however long it waits.
fn never_again(w: &World, co: &Co, sent: usize) {
    for _ in 0..4 { minutes(16); tick(w); }
    assert_eq!((prompts_of(w, co).len(), lost(w, co).len()), (sent, 1), "{:?}", prompts_of(w, co));
}

#[test]
fn a_wake_its_program_swallowed_goes_in_again_after_the_gap_and_is_not_counted() {
    let w = pilot_world();
    let (co, id) = swallowed(&w);
    minutes(14); tick(&w);
    assert!(record(&co).at("wake").b("typedAt"), "not judged before its 15 minutes");
    agent(&w, &co, "swallows", json!(false));
    minutes(1); tick(&w);
    let ap = record(&co);
    assert_eq!((ap.i("woke"), ap.arr("wakes").len(), ap.i("unanswered")), (1, 1, 1), "{ap:?}");
    assert!(ap.at("wake").is_null() && ap.arr("pending").iter().any(|r| r.s("task") == id), "{ap:?}");
    minutes(9); tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), 1, "within the gap");
    w.script(json!({ "coordinator": [{ "said": "On it." }] }));
    minutes(1); tick(&w); tick(&w);
    assert_eq!(prompts_of(&w, &co)[1..], [added(&[&id])]);
    assert_eq!((record(&co).i("woke"), record(&co).i("unanswered")), (2, 0));
    never_again(&w, &co, 2);
}

#[test]
fn reasons_that_came_in_meanwhile_go_in_with_the_lost_ones_once() {
    let w = pilot_world();
    let (co, a) = swallowed(&w);
    let b = w.add("Two");
    minutes(5); tick(&w);
    agent(&w, &co, "swallows", json!(false));
    minutes(10); tick(&w);
    w.script(json!({ "coordinator": [{ "said": "On it." }] }));
    minutes(10); tick(&w); tick(&w);
    let sent = prompts_of(&w, &co)[1..].to_vec();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!([&a, &b].iter().all(|i| sent[0].matches(&format!("{} was added", short(i))).count() == 1), "{sent:?}");
    never_again(&w, &co, 2);
}

#[test]
fn after_three_losses_in_a_row_it_needs_you() {
    let w = pilot_world();
    let (co, id) = swallowed(&w);
    for n in 1..=3 {
        minutes(15); tick(&w);
        assert_eq!((record(&co).i("unanswered"), record(&co).b("needsYou"), lost(&w, &co).len()), (n, n == 3, n as usize));
        minutes(10); tick(&w);
    }
    assert_eq!(lost(&w, &co), vec![added(&[&id]); 3], "no fourth");
    assert_eq!(sw::autopilot::shown::view(&co, sw::clock::now()).s("state"), "needs you");
    assert!(record(&co).arr("pending").iter().any(|r| r.s("task") == id), "kept for when you turn it on again");
}

#[test]
fn a_wake_in_the_conversation_is_never_sent_again_though_its_turn_takes_hours() {
    let w = pilot_world();
    let co = quiet(&w);
    let id = w.add("One");
    w.script(json!({ "coordinator": [{ "said": "On it.", "status": "working" }] }));
    tick(&w);
    for _ in 0..12 { minutes(16); tick(&w); }
    let ap = record(&co);
    assert_eq!((ap.i("woke"), ap.i("unanswered"), ap.arr("wakes").len()), (2, 1, 2), "{ap:?}");
    assert!(ap.arr("pending").is_empty() && !ap.arr("wakes")[1].b("unsure"), "{ap:?}");
    end_turn(&w, &co); tick(&w); minutes(11); tick(&w);
    assert_eq!(prompts_of(&w, &co)[1..], [added(&[&id])]);
}

#[test]
fn a_program_still_at_work_may_hold_the_wake_so_it_is_looked_for_again_once_that_rests() {
    let w = pilot_world();
    let (co, id) = swallowed(&w);
    busy(&w, &co);
    for _ in 0..4 { minutes(16); tick(&w); }
    assert!(record(&co).at("wake").b("typedAt") && record(&co).arr("pending").is_empty());
    // it took it out of its own queue in the end
    save(&file(&co), &line(&added(&[&id]), true));
    end_turn(&w, &co); tick(&w);
    assert_eq!(record(&co).arr("wakes")[1].at("answered"), &json!(true));
    never_again(&w, &co, 1);
}

#[test]
fn a_conversation_that_cannot_be_read_says_nothing_so_the_wake_stays_sent_and_the_record_says_so() {
    let w = pilot_world();
    let (co, _) = swallowed(&w);
    let f = file(&co);
    std::fs::remove_file(&f).unwrap(); std::fs::create_dir(&f).unwrap(); // no read of it succeeds, whoever runs the test
    never_again(&w, &co, 1);
    let ap = record(&co);
    assert_eq!((ap.i("woke"), ap.arr("wakes")[1].at("answered"), ap.arr("wakes")[1].b("unsure")), (2, &json!(false), true), "{ap:?}");
    assert!(ap.arr("pending").is_empty());
}

#[test]
fn a_turn_that_ended_with_nothing_saved_of_it_is_waited_for_and_never_sent_again() {
    // saved a few minutes late: answered
    let w = pilot_world();
    let (co, id) = swallowed(&w);
    end_turn(&w, &co); tick(&w);
    assert!(record(&co).arr("wakes")[1].at("answered").is_null(), "not known yet");
    minutes(5); save(&file(&co), &line(&added(&[&id]), true)); tick(&w);
    assert_eq!(record(&co).arr("wakes")[1].at("answered"), &json!(true));
    never_again(&w, &co, 1);
    drop(w);
    // never saved: not known
    let w = pilot_world();
    let (co, _) = swallowed(&w);
    end_turn(&w, &co); tick(&w);
    never_again(&w, &co, 1);
    assert!(record(&co).arr("wakes")[1].b("unsure"), "{:?}", record(&co));
}

#[test]
fn a_chat_of_yours_in_the_same_folder_says_nothing_of_a_turn_that_was_not_saved() {
    let w = pilot_world();
    let (co, _) = swallowed(&w);
    end_turn(&w, &co); tick(&w);
    minutes(5); save_beside(&co, &line("What does this repo do?", true));
    agent(&w, &co, "swallows", json!(false));
    never_again(&w, &co, 1);
    let ap = record(&co);
    assert!(ap.arr("wakes")[1].b("unsure") && ap.arr("pending").is_empty() && ap.i("woke") == 2, "{ap:?}");
}

#[test]
fn a_turn_that_ended_while_the_conversation_cannot_be_read_is_marked_as_not_known() {
    let w = pilot_world();
    let (co, _) = swallowed(&w);
    let f = file(&co);
    std::fs::remove_file(&f).unwrap(); std::fs::create_dir(&f).unwrap();
    end_turn(&w, &co); tick(&w);
    never_again(&w, &co, 1);
    let ap = record(&co);
    assert_eq!((ap.arr("wakes")[1].at("answered"), ap.arr("wakes")[1].b("unsure"), ap.i("unanswered")), (&json!(true), true, 0), "{ap:?}");
}

#[test]
fn a_turn_of_something_else_that_ended_is_no_answer_to_a_lost_wake() {
    let w = pilot_world();
    let (co, id) = swallowed(&w);
    minutes(1); save(&file(&co), &line("A helper finished.", false));
    end_turn(&w, &co); tick(&w);
    agent(&w, &co, "swallows", json!(false));
    minutes(14); tick(&w);
    assert!(record(&co).arr("pending").iter().any(|r| r.s("task") == id), "{:?}", record(&co));
    minutes(10); tick(&w);
    assert_eq!(prompts_of(&w, &co)[1..], [added(&[&id])]);
}

#[test]
fn a_wake_that_went_into_another_conversation_of_its_folder_arrived() {
    let w = pilot_world();
    let (co, id) = swallowed(&w);
    // `/clear` began a new one, and the wake is its first message
    save_beside(&co, &line(&added(&[&id]), true));
    never_again(&w, &co, 1);
    assert_eq!(record(&co).i("woke"), 2);
}

/// The wake stays typed in its box, every enter lost; `beside`: what else stands there 15 minutes on.
fn left_in_its_box(w: &World, beside: &str) -> (Co, String, String) {
    let co = quiet(w);
    agent(w, &co, "draws", json!(true));
    let ids = [w.add("One"), w.add("Two"), w.add("Three"), w.add("Four")];
    w.patch(|s| { s["swallow"] = json!(1); s["deaf"] = json!(3); });
    tick(w);
    let wake = added(&ids.iter().collect::<Vec<_>>());
    assert_eq!(agent_now(w, &co).s("box"), wake);
    agent(w, &co, "box", json!(format!("{wake}{beside}")));
    let keys = agent_now(w, &co).arr("keys").len();
    minutes(15); tick(w);
    assert!(!agent_now(w, &co).arr("keys")[keys..].contains(&json!("enter")), "nothing is sent");
    let whole = format!("{wake}{beside}");
    (co, wake, whole)
}

#[test]
fn the_words_of_a_lost_wake_do_not_stay_in_its_box() {
    let w = pilot_world();
    let (co, wake, _) = left_in_its_box(&w, "");
    assert!(agent_now(&w, &co).at("box").is_null(), "{:?}", agent_now(&w, &co).at("box"));
    minutes(10); tick(&w);
    assert_eq!(prompts_of(&w, &co)[1..], [wake], "on its own, once");
}

#[test]
fn words_of_yours_beside_a_lost_wake_are_neither_sent_nor_deleted() {
    let w = pilot_world();
    let (co, _, whole) = left_in_its_box(&w, " and stop");
    minutes(10); tick(&w); tick(&w);
    assert_eq!(agent_now(&w, &co).s("box"), whole);
    assert_eq!(prompts_of(&w, &co).len(), 1, "the next wake waits for your words");
    assert!(!agent_now(&w, &co).arr("keys").contains(&json!("backspace")));
}
