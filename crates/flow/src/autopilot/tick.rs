//! Who wakes the coordinators on autopilot: the keeper (and an open board), beside the automations, once a second, so
//! it works with the board closed. Each tick, for each coordinator on autopilot: the end of its turn is seen, also of
//! one typed straight into its terminal (a wake answered; one still queued when such a turn runs or ended waits again);
//! a wake that waited 15 minutes is unanswered, or was never sent when it is nowhere in the conversation (lost.rs); a
//! failed start is said; the board's events and its timer add reasons; and when nothing holds it back the reasons go
//! out as one wake. Nothing holds it back once: it is awake by its hours, past `autopilot.gap` since its last turn
//! ended (but for the wake of turning on), under
//! `autopilot.wakesPerDay`, at rest with no message of yours waiting, and with room, a task that needs looking after, a
//! question of a task it added in a turn of yours (asks.rs) or a review's end (reviewed.rs).
//! A reason that is only the timer goes only when the free look (look.rs) finds the board changed, or when it is idle
//! with room (idle.rs), then at most as often as its backed-off timer allows.
use super::care::needing;
use super::events::{look as events, reason};
use super::idle::{idle, noted, timer_gap};
use super::limits::{board_tasks, room};
use super::look::snapshot;
use super::lost::{clear_box, fate, never_sent, Fate};
use super::record::{change, count, roll, words};
use super::wake::{merged, pull_back, queue, rewrite, text_of, waiting};
use crate::coordinator::co::Co;
use crate::coordinator::state::{all, get, pumping};
use crate::herdr::Herdr;
use crate::json::*;
use crate::store::settings::pilot_values::awake;
use crate::store::settings::values::ms;

/// How long a wake may wait for its turn to end before it counts as unanswered.
pub const ANSWER_MS: i64 = 15 * 60000;
/// Every coordinator of this herdr session that is on autopilot.
pub fn autopilot_tick(socket: &str, now: i64) {
    let on: Vec<Co> = all(socket).into_iter().filter(super::record::is_on).collect();
    if on.is_empty() { return; }
    let board = board_tasks();
    for co in on { tick(&co, &board, now); }
}
/// What herdr says of its pane: at rest, the count of turns it finished, and in a turn (neither: at a dialog). None: no
/// program there.
fn seen(co: &Co, c: &Obj) -> Option<(bool, Value, bool)> {
    if !c.b("pane") { return None; }
    let a = Herdr::new(Some(co.socket.clone())).agent_get(c.s("pane")).ok().flatten()?;
    Some((["idle", "done"].contains(&a.s("agent_status")), a.at("completion_seq").clone(), a.s("agent_status") == "working"))
}
/// What `autopilot.gap` counts from: the end of its last turn, however it was started, or turning on.
pub fn gap_from(ap: &Obj) -> i64 { ap.i("endAt").max(ap.i("since")).max(ap.i("gapFrom")) }
fn mine(m: &Value) -> bool { !m.b("autopilot") }
pub fn tick(co: &Co, board: &[Obj], now: i64) {
    super::half_typed::check(co); // a wake glued to words you typed is no wake
    let Some(c) = get(co) else { return };
    let look = seen(co, &c);
    let (judged, fate) = (c.at("autopilot").at("wake").t("id"), fate(co, &c, &look, now));
    let (approve, retries, when) = (words(co, "autopilot.approve") == "yes", count(co, "autopilot.retries"), words(co, "autopilot.when"));
    let (gap, every, per_day, after) = (ms(&words(co, "autopilot.gap")), ms(&words(co, "autopilot.every")), count(co, "autopilot.wakesPerDay"), count(co, "autopilot.needsYouAfter"));
    let hours = words(co, "autopilot.hours");
    // A coordinator that asks before it acts would wait at a permission prompt: it shows `needs you`, and sleeps.
    let ask_first = words(co, "coordinator.access") == "ask";
    let (mut kick, mut lost) = (false, false);
    let _ = change(co, |ap, c| {
        if !ap.b("on") { return false; }
        roll(ap, now);
        let fate = if ap.at("wake").s("id") == judged { fate } else { Fate::AsEver };
        let ended_at = |ap: &mut Obj, c: &Obj, wake: bool| { ap.put("endAt", now); ap.put("seenId", c.t("typedId")); let s = snapshot(co, ap, board, now); noted(ap, &s, wake); ap.put("snap", s); };
        let count_one = |ap: &mut Obj, answered: bool| {
            let n = if answered { 0 } else { ap.i("unanswered") + 1 };
            ap.put("unanswered", n);
            if n >= after { ap.put("needsYou", true); }
        };
        let judge = |ap: &mut Obj, answered: bool| {
            let mut w = ap.arr("wakes").to_vec();
            if let Some(last) = w.last_mut() { last["answered"] = json!(answered); if matches!(fate, Fate::Unsure { .. }) && ap.at("wake").b("typedAt") { last["unsure"] = json!(true); } }
            ap.put("wakes", w);
            count_one(ap, answered);
        };
        // It never arrived: its reasons wait again, for the next wake after the gap.
        if fate == Fate::Lost { never_sent(ap, c, now); count_one(ap, false); lost = true; }
        // The turn the last message typed in started has ended: a wake's is answered.
        if let Some((rest, seq, working)) = &look {
            let another = super::turn::another_ended(ap, c, *rest, seq);
            let mark = c.at("mark");
            // The wake's own turn ended: one typed straight into its terminal after it, while herdr leaves completion_seq
            // out, is not autopilot's (turn.rs).
            if *rest && !seq.is_null() && mark.i("run") == c.i("startedAt") && *seq != *mark.at("seq") && ap.at("turn").s("id") == c.s("typedId") {
                if let Some(t) = ap.get_mut("turn").and_then(|t| t.as_object_mut()) { t.put("ended", true); }
            }
            if *rest && !seq.is_null() && mark.i("run") == c.i("startedAt") && *seq != *mark.at("seq") && c.b("typedId") && c.s("typedId") != ap.s("seenId") && fate != Fate::Later {
                let typed = ap.at("wake").b("typedAt");
                ended_at(ap, c, typed);
                if typed { judge(ap, fate != Fate::Unsure { answered: false }); ap.put("wake", Value::Null); }
            } else if another { ap.put("gapFrom", now); } // typed in its terminal: for the gap only, not the timer or its look
            // Such a turn runs, or just ended, while a wake waits in the queue: it would go in amid your conversation.
            if (*working || another) && !pumping(c) { pull_back(c, ap, true); }
        }
        // 15 minutes on: a typed wake whose turn has not ended, or one still held in the queue, is unanswered.
        if fate != Fate::Later && ap.at("wake").is_object() && now - ap.at("wake").i(if ap.at("wake").b("typedAt") { "typedAt" } else { "at" }) >= ANSWER_MS {
            if ap.at("wake").b("typedAt") { judge(ap, false); ap.put("wake", Value::Null); ended_at(ap, c, false); }
            else { pull_back(c, ap, true); judge(ap, false); ap.put("endAt", now); }
        }
        // A start that failed: not a wake. Only turning on stays waiting, and the gap starts as if a turn had ended.
        if waiting(c, ap) && c.b("error") && !pumping(c) {
            let why = c.t("error");
            pull_back(c, ap, true);
            let p: Vec<Value> = ap.arr("pending").iter().filter(|r| r.s("why") == "on").cloned().collect();
            ap.put("pending", p); ap.put("endAt", now); ap.put("failedAt", now); ap.put("couldNot", why);
        }
        // What happened, and the timer.
        // Asking first now: a wake not typed in yet is taken back, its reasons kept for when it may wake again.
        if ask_first && waiting(c, ap) { pull_back(c, ap, true); }
        let happened = events(co, ap, board, &when, approve, retries);
        let mut pending = merged(ap.arr("pending"), &happened);
        // The timer counts from when its last wake ended, or from its last look that found nothing new; missed ticks
        // are not caught up.
        let ended = ap.i("endAt").max(ap.i("since"));
        if every > 0 && now >= ended.max(ap.i("timerAt")) + every && !pending.iter().any(|r| r.s("why") == "timer") { pending.push(reason("timer", "", "")); ap.put("timerAt", now); }
        ap.put("pending", pending.clone());
        if pending.is_empty() { return true; }
        // One wake in the queue at most: one not typed in yet takes the new reasons in.
        if waiting(c, ap) {
            let all = merged(ap.at("wake").arr("reasons"), &pending);
            let text = text_of(&all);
            rewrite(c, ap, &text, &all); ap.put("pending", Vec::<Value>::new());
            return true;
        }
        // What holds it back.
        let on_wake = pending.iter().any(|r| r.s("why") == "on") && now - ap.i("failedAt") >= gap;
        let busy = look.as_ref().map(|(rest, ..)| !rest).unwrap_or(false) || c.arr("queue").iter().any(mine) || ap.at("wake").b("typedAt");
        if ap.b("needsYou") || ask_first || !awake(&hours, now) || ap.i("woke") >= per_day || busy { return true; }
        if !on_wake && now < gap_from(ap) + gap { return true; }
        // A question of a task it added in a turn of yours, and a review's end, go out also with no room (asks.rs,
        // reviewed.rs).
        if !room(co, ap, board, now) && needing(ap, board, approve).is_empty() && !super::asks::held(co, ap, board, &pending) && !super::reviewed::held(board, &pending) { return true; }
        // A reason that is only the timer goes only when the board changed since its last wake ended, or when it is idle
        // with room and its timer, backed off after wakes that changed nothing, is due: an idle autopilot never stalls.
        let due_idle = idle(co, ap, board, now) && now >= ended + timer_gap(every, ap);
        if pending.iter().all(|r| r.s("why") == "timer") && !due_idle && ap.s("snap") == snapshot(co, ap, board, now) { ap.put("pending", Vec::<Value>::new()); return true; }
        let text = text_of(&pending);
        queue(c, ap, &text, &pending); kick = true;
        ap.put("pending", Vec::<Value>::new());
        true
    });
    if lost { clear_box(co, &Herdr::new(Some(co.socket.clone())), c.s("pane")); }
    if kick { crate::coordinator::requests::kick(co); }
}
