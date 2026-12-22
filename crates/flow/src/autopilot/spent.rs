//! The wakes of today, and what is said once `autopilot.wakesPerDay` of them are used: that none is left, when the next
//! can come (the next day, within `autopilot.hours` and past `autopilot.gap`) and what waits for it. The reasons that
//! arrive meanwhile stay in the record (`pending`), and the first wake of the new day names them (tick.rs).
use super::record::{count, day_of, get, words};
use super::shown::state_word;
use super::wake::why_words;
use crate::coordinator::co::Co;
use crate::json::*;
use crate::store::settings::pilot_values::awake_from;
use crate::store::settings::values::ms;
use chrono::{Days, Local, NaiveTime, TimeZone};

/// Its state word while none is left.
pub const NONE_LEFT: &str = "no wakes left today";
/// The wakes typed in today. A record of another day counts none yet.
pub fn woke(ap: &Obj, now: i64) -> i64 { if ap.s("day") == day_of(now) { ap.i("woke") } else { 0 } }
pub fn none_left(co: &Co, ap: &Obj, now: i64) -> bool { woke(ap, now) >= count(co, "autopilot.wakesPerDay") }
/// "6 of 24 used today".
pub fn used(co: &Co, ap: &Obj, now: i64) -> String { format!("{} of {} used today", woke(ap, now), count(co, "autopilot.wakesPerDay")) }
/// When the next day begins, on this machine.
fn tomorrow(now: i64) -> i64 {
    let day = Local.timestamp_millis_opt(now).single().and_then(|t| t.date_naive().checked_add_days(Days::new(1)));
    day.and_then(|d| d.and_time(NaiveTime::MIN).and_local_timezone(Local).earliest()).map(|t| t.timestamp_millis()).unwrap_or(now)
}
/// "next can come from 00:00", "next can come from Mon 09:00".
pub fn next(co: &Co, ap: &Obj, now: i64) -> String {
    let at = tomorrow(now).max(super::tick::gap_from(ap) + ms(&words(co, "autopilot.gap")));
    format!("next can come from {}", crate::usage::words::hm(awake_from(&words(co, "autopilot.hours"), at), now))
}
/// When the next can come, and what waits for it: "next can come from 00:00 · waiting: HSW-84 finished".
pub fn line(co: &Co, ap: &Obj, now: i64) -> String {
    let waits = why_words(ap.arr("pending"));
    if waits.is_empty() { next(co, ap, now) } else { format!("{} · waiting: {waits}", next(co, ap, now)) }
}
/// The same for herdr's sidebar, under `no wakes left today`; None while that is not where it stands.
pub fn told(co: &Co, now: i64) -> Option<String> {
    let ap = get(co);
    (state_word(co, &ap, &[], now) == NONE_LEFT).then(|| line(co, &ap, now))
}
