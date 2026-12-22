//! Once `autopilot.wakesPerDay` wakes are used: its row, `autopilot show` and herdr's sidebar say that none is left and
//! when the next can come, the reasons that arrive are listed as waiting, and the next day's first wake names them.
use super::{at_local, last_prompt, on_and_quiet};
use crate::common;
use common::pilot::*;
use common::*;
use sw::coordinator::co::Co;
use sw::json::*;

fn show() -> String { ok(&["autopilot", "show", "--project", "proj"]) }
fn view(co: &Co) -> Value { sw::autopilot::shown::view(co, sw::clock::now()) }
/// What herdr's sidebar says of its pane now.
fn sidebar(w: &World, co: &Co) -> String {
    let _ = std::fs::remove_file(sw::store::marks::stamp_file(&co.mark("coordinator-sidebar")));
    sw::coordinator::sidebar::tell_sidebar(co);
    w.state().arr("metadata").iter().map(|m| m.arr("args").iter().map(text).collect::<Vec<_>>().join(" ")).filter(|a| a.contains("--display-agent")).last().unwrap_or_default()
}

#[test]
fn todays_wakes_are_counted_and_with_none_left_the_reasons_wait_by_name_for_the_next_days_first() {
    let w = pilot_world();
    let co = proj(&w);
    sw::clock::set(Some(at_local(9, 0)));
    on_and_quiet(&w, &co, &["--autopilot.every", "none", "--autopilot.gap", "1m", "--autopilot.wakesPerDay", "2"]);
    // below the limit: the count, and all else as it was
    let s = show();
    assert!(s.contains("Wakes: 1 of 2 used today · no timer · on ") && !s.contains("Waiting for the next wake"), "{s}");
    assert_eq!((view(&co).s("state"), view(&co).s("status")), ("on", "Autopilot · 0 of 5 today"));
    assert!(sidebar(&w, &co).contains("--display-agent proj coordinator · idle --title"), "{}", sidebar(&w, &co));
    // the last one of the day
    w.add("One"); minutes(2); tick(&w); tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), 2);
    assert_eq!((view(&co).s("state"), view(&co).s("status")), ("no wakes left today", "Autopilot · no wakes left today · next can come from 00:00"));
    // what happens now is kept, and said as waiting
    let (a, b) = (w.add("Two"), w.add("Three"));
    minutes(2); tick(&w);
    let waits = format!("{} was added, {} was added", short(&a), short(&b));
    assert_eq!(view(&co).s("status"), format!("Autopilot · no wakes left today · next can come from 00:00 · waiting: {waits}"));
    assert!(view(&co).s("line").starts_with("autopilot no wakes left today · ") && view(&co).s("line").ends_with(" · next can come from 00:00"), "{}", view(&co).s("line"));
    let s = show();
    assert!(s.contains("Wakes: 2 of 2 used today") && s.contains(&format!("\nWaiting for the next wake: {waits}\n")), "{s}");
    let m = sidebar(&w, &co);
    assert!(m.contains("--display-agent proj coordinator · no wakes left today --title") && m.contains(&format!("summary=next can come from 00:00 · waiting: {waits}")), "{m}");
    assert_eq!(prompts_of(&w, &co).len(), 2);
    // the next day: one wake, naming both
    sw::clock::set(Some(at_local(0, 1))); tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), 3);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {waits}"));
    tick(&w);
    assert!(show().contains("Wakes: 1 of 2 used today") && !show().contains("Waiting for the next wake"), "{}", show());
    assert!(sidebar(&w, &co).contains("--display-agent proj coordinator · idle --title"), "{}", sidebar(&w, &co));
}

#[test]
fn the_next_can_come_within_its_hours_and_a_task_under_way_hides_nothing_of_it() {
    let w = pilot_world();
    let co = proj(&w);
    sw::clock::set(Some(at_local(12, 0)));
    on_and_quiet(&w, &co, &["--autopilot.every", "none", "--autopilot.wakesPerDay", "1", "--autopilot.hours", "10:00-18:00"]);
    let day = |ms: i64| { use chrono::TimeZone; chrono::Local.timestamp_millis_opt(ms).unwrap().format("%a").to_string() };
    let next = format!("Autopilot · no wakes left today · next can come from {} 10:00", day(at_local(10, 0)));
    assert_eq!(view(&co).s("status"), next);
    let id = sw::autopilot::add::add(&co, &w.root, "Its own", Default::default(), &[], false).unwrap().task.t("id");
    sw::store::tasks::set(&id, serde_json::json!({ "stage": "approval" })).unwrap();
    assert_eq!(view(&co).s("status"), next);
    // more wakes a day: as before at once
    ok(&["autopilot", "on", "--project", "proj", "--autopilot.wakesPerDay", "3"]);
    assert!(view(&co).s("status").starts_with(&format!("Working on {}", short(&id))), "{}", view(&co).s("status"));
}

#[test]
fn awake_hours_begin_at_the_next_day_they_name() {
    use sw::store::settings::pilot_values::awake_from;
    let at = at_local(0, 0);
    assert_eq!(awake_from("any", at), at);
    assert_eq!(awake_from("22:00-06:00", at), at, "the night goes on past midnight");
    assert_eq!(awake_from("09:30-18:00", at), at_local(9, 30));
    let weekday = { use chrono::{Datelike, TimeZone}; chrono::Local.timestamp_millis_opt(at).unwrap().weekday().num_days_from_monday() as usize };
    let before = sw::store::settings::pilot_values::DAYS[(weekday + 6) % 7];
    let found = awake_from(&format!("{before} 09:00-10:00"), at);
    assert!(sw::store::settings::pilot_values::awake(&format!("{before} 09:00-10:00"), found) && found > at + 5 * 86_400_000 && found < at + 7 * 86_400_000);
}
