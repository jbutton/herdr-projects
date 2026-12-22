//! A reading that says a window is used up, over 12 hours old with nothing newer, says nothing of now: one task held
//! back for it goes on, and the rest wait for the reading its first answer gives. A fresh one holds as before.
use super::*;
use sw::agents::read_window::{Reading, Window};
use sw::store::usage::now_of;
use sw::usage::words::FIRST_LINE;

/// Both windows of a program, as an agent of it left them at `at`: the week at `week` percent until `resets`.
fn week(kind: &str, at: i64, week: f64, resets: i64) {
    let windows = vec![Window { name: "5h".into(), pct: 5.0, resets: at + 5 * HOUR }, Window { name: "week".into(), pct: week, resets }];
    let full = week >= 100.0;
    sw::store::usage::fold(kind, &Reading { at, extra: full, resets: if full { resets } else { 0 }, windows, ..Default::default() }, at);
}
fn housekeep(w: &World, now: i64) { at(now); sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); }
fn stages(ids: &[String]) -> Vec<String> { ids.iter().map(|i| settle(i).t("stage")).collect() }
/// Three tasks held in the queue under `setting`, Claude's week read as full just before; the time it was read, its reset.
fn three_held(setting: &str) -> (World, Vec<String>, i64, i64) {
    let w = world_with(Opts { repo: true, settings: json!({ "usage.extra": setting }), ..Default::default() });
    w.script(json!({ "worker": vec![json!({ "status": "working" }); 6] }));
    let t0 = sw::clock::now();
    at(t0);
    let resets = t0 + 120 * HOUR;
    week("claude", t0, 100.0, resets);
    let ids: Vec<String> = ["One", "Two", "Three"].iter().enumerate().map(|(n, name)| { at(t0 + n as i64); let id = w.add(name); delegate(&id); id }).collect();
    assert_eq!(stages(&ids), ["queued"; 3]);
    (w, ids, t0, resets)
}

#[test]
fn usage_a_full_reading_holds_for_12_hours_and_then_lets_one_task_start_and_the_rest_once_a_new_one_shows_room() {
    let (w, ids, t0, resets) = three_held("defer");
    housekeep(&w, t0 + 12 * HOUR);
    assert_eq!(stages(&ids), ["queued"; 3], "recent, its reset ahead: it is trusted");
    let t1 = t0 + 12 * HOUR + 60_000;
    housekeep(&w, t1);
    assert_eq!(stages(&ids), ["working", "queued", "queued"]);
    let t = task(&ids[1]);
    assert_eq!((t.s("msg"), t.at("usageWait").b("you"), sw::notify::event_of(&t)), (FIRST_LINE, false, ""));
    // However long its first answer takes, nobody else starts; the old reading read again changes nothing.
    week("claude", t0, 100.0, resets);
    housekeep(&w, t1 + HOUR);
    assert_eq!(stages(&ids), ["working", "queued", "queued"]);
    week("claude", t1 + HOUR, 3.0, resets);
    housekeep(&w, t1 + HOUR + 10_000);
    assert_eq!(stages(&ids), ["working"; 3]);
}

#[test]
fn usage_the_first_tasks_new_reading_still_full_holds_the_rest_as_a_fresh_one_does() {
    let (w, ids, t0, resets) = three_held("defer");
    let t1 = t0 + 13 * HOUR;
    housekeep(&w, t1);
    assert_eq!(stages(&ids), ["working", "queued", "queued"]);
    week("claude", t1 + 60_000, 100.0, resets);
    housekeep(&w, t1 + 120_000);
    assert_eq!(stages(&ids[1..]), ["queued"; 2]);
    assert!(task(&ids[1]).s("msg").starts_with("waiting for the usage window: resets "), "{}", task(&ids[1]).s("msg"));
}

#[test]
fn usage_the_first_task_over_with_nothing_read_lets_the_next_one_go() {
    let (w, ids, t0, _) = three_held("ask");
    housekeep(&w, t0 + 13 * HOUR);
    assert_eq!(stages(&ids), ["working", "queued", "queued"], "under ask too");
    sw::store::tasks::set(&ids[0], json!({ "stage": "done" })).unwrap();
    housekeep(&w, t0 + 14 * HOUR);
    assert_eq!(stages(&ids[1..]), ["working", "queued"]);
    // You start the last one yourself: it does not wait for the one ahead.
    sw::actions::limits::carry_on(&ids[2], false).unwrap();
    assert_eq!(settle(&ids[2]).s("stage"), "working");
}

#[test]
fn usage_tasks_stopped_at_work_carry_on_one_first_on_an_old_reading() {
    let w = world();
    let one = at_work(&w, "claude", json!({ "usage.extra": "defer" }));
    let two = at_work(&w, "claude", json!({ "usage.extra": "defer" }));
    let t0 = sw::clock::now();
    let resets = (t0 + 120 * HOUR) / 1000 * 1000;
    for id in [&one, &two] { claude_window(id, t0, 100.0, resets); }
    tick(&w, t0 + 10_000);
    let ids = [one, two];
    assert_eq!(stages(&ids), ["stopped"; 2]);
    limits(&w, t0 + 12 * HOUR);
    assert_eq!(stages(&ids), ["stopped"; 2]);
    let t1 = t0 + 13 * HOUR;
    assert!(now_of("claude", t1).old && !now_of("claude", t1).known);
    limits(&w, t1);
    let mut now = stages(&ids); now.sort();
    assert_eq!(now, ["stopped", "working"]);
    limits(&w, t1 + HOUR);
    let mut now = stages(&ids); now.sort();
    assert_eq!(now, ["stopped", "working"], "the other waits for the new reading");
    week("claude", t1 + HOUR, 3.0, resets);
    limits(&w, t1 + HOUR + 10_000);
    assert_eq!(stages(&ids), ["working"; 2]);
}

#[test]
fn usage_the_first_task_at_a_dialog_with_nothing_read_lets_the_next_one_go() {
    let (w, ids, t0, _) = three_held("defer");
    housekeep(&w, t0 + 13 * HOUR);
    assert_eq!(stages(&ids), ["working", "queued", "queued"]);
    let pane = task(&ids[0]).at("link").t("pane");
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!("blocked"); } } });
    housekeep(&w, t0 + 14 * HOUR);
    assert_eq!(row(&ids[0]).s("state"), "blocked");
    assert_eq!(stages(&ids), ["working", "working", "queued"], "one more, not the whole queue");
    housekeep(&w, t0 + 15 * HOUR);
    assert_eq!(stages(&ids), ["working", "working", "queued"]);
}

#[test]
fn usage_a_stopped_task_you_carry_on_yourself_is_the_first() {
    let w = world();
    let ids = [at_work(&w, "claude", json!({ "usage.extra": "defer" })), at_work(&w, "claude", json!({ "usage.extra": "defer" }))];
    let t0 = sw::clock::now();
    for id in &ids { claude_window(id, t0, 100.0, (t0 + 120 * HOUR) / 1000 * 1000); }
    tick(&w, t0 + 10_000);
    assert_eq!(stages(&ids), ["stopped"; 2]);
    at(t0 + 13 * HOUR);
    sw::actions::limits::carry_on(&ids[0], false).unwrap();
    limits(&w, t0 + 13 * HOUR + 5000);
    assert_eq!(stages(&ids), ["working", "stopped"]);
    limits(&w, t0 + 14 * HOUR);
    assert_eq!(stages(&ids), ["working", "stopped"]);
}
