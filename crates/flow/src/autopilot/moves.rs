//! Your stuck tasks in an autopilot turn: under `autopilot.answerYours yes`, a wake may also move on a task of yours
//! (yours.rs says which are) that is stuck through the board's own fault. `finish` one whose row says "Finishing" while
//! its agent is at rest; `retry`, without words of its own, one that failed only because the board could not send its
//! agent the instructions. Neither when you acted in the task's own tab since the board last typed there: then it is
//! yours to go on with. Everything else stays refused, and the refusal says which condition is missing. Each such
//! command is kept on the task as autopilot's (yours.rs: keep).
use super::care::{row_now, stuck_finishing};
use super::record::{count, key_of};
use super::yours::{answers, humans, ANSWER};
use crate::agents::{acts::acts, installed::read_turn_of, talk::file_of};
use crate::coordinator::co::Co;
use crate::json::*;
use crate::store::repos::cwd_of;
use crate::store::said_by::senders;
use std::path::Path;

const FINISH: &str = "It may finish a task of the human's only while its row says Finishing and its agent is at rest";
const RETRY: &str = "It may retry a task of the human's only when it failed because the board could not send its agent the instructions";
const TAB: &str = "The human acted in this task's own tab since the board last typed there: it is theirs to go on with.";

/// Did you act in the task's own tab since the board last typed there: words, a shell line or a command that the board
/// did not type, or a turn stopped by hand? Read from the whole saved conversation (agents/acts.rs), whatever came after.
/// With none to read, what herdr saw says it.
pub fn acted_in_tab(t: &Obj) -> bool {
    let kind = t.s("agent");
    let Some(all) = file_of(kind, t.so("transcript").map(Path::new), t.s("session"), &cwd_of(t)).and_then(|f| acts(kind, &f)) else { return t.s("turnBy") == "typed" };
    let (stops, sent): (Vec<_>, Vec<_>) = all.into_iter().partition(|a| a.stop);
    let board = senders(t.s("id")).board_typed(&sent.iter().map(|a| (a.text.as_str(), a.at)).collect::<Vec<_>>());
    let since = board.iter().flatten().copied().max().unwrap_or(0).max(t.at("unsent").i("at"));
    stops.iter().any(|a| a.at > since) || sent.iter().zip(&board).any(|(a, b)| b.is_none() && a.at > since)
}
/// What this task of yours lacks for a wake's `finish`, in words. None: nothing.
fn finish_lacks(t: &Obj) -> Option<String> {
    if !stuck_finishing(t) {
        let row = row_now(t);
        let live = row.at("live").s("status");
        if t.s("stage") == "working" && ["working", "blocked", "unknown"].contains(&live) { return Some(format!("{FINISH}: herdr does not show its agent at rest.")); }
        return Some(format!("{FINISH}: its row does not say Finishing."));
    }
    acted_in_tab(t).then(|| TAB.into())
}
/// Its failure is the board's own: the instructions never went in, and it still holds them.
fn unsent(t: &Obj) -> bool { !t.b("archivedAt") && t.s("stage") == "failed" && t.at("failure").s("stage") == "send" && t.b("unsent") }
/// The retries this coordinator's autopilot gave the task since its agent last worked: one that helped counts no more.
fn retried(co: &Co, t: &Obj) -> i64 {
    t.arr("autopilotSent").iter().filter(|e| e.s("sent") == "retry" && e.s("by") == key_of(co) && e.i("at") >= t.i("workedAt")).count() as i64
}
/// The same for its `retry`. `words`: it came with words of its own, which such a retry never sends.
fn retry_lacks(co: &Co, t: &Obj, words: bool) -> Option<String> {
    if !unsent(t) { return Some(format!("{RETRY}: this one did not.")); }
    if words { return Some("A retry of a task of the human's hands its agent the same instructions again: run it without words of your own.".into()); }
    if acted_in_tab(t) { return Some(TAB.into()); }
    (retried(co, t) >= count(co, "autopilot.retries")).then(|| "Its retries of that task are used (autopilot.retries): it is the human's now.".into())
}
/// Why a `finish` (or a `retry`) of a task it does not look after is refused; None: it may run. `own`: the rule for a
/// task that is no such task of yours (another area's, another autopilot's, one left to you, a chat).
pub fn refusal(co: &Co, ap: &Obj, cmd: &str, t: &Obj, words: bool, own: &str) -> Option<String> {
    if !humans(co, ap, t) { return Some(own.into()); }
    if !answers(co) { return Some(format!("{own} {} ({ANSWER} yes would allow it).", if cmd == "finish" { FINISH } else { RETRY })); }
    if cmd == "finish" { finish_lacks(t) } else { retry_lacks(co, t, words) }
}
/// Its background work still runs, as far as its saved conversation says: then "Finishing" is a wait, not a miss.
fn still_waits(t: &Obj) -> bool {
    let turn = read_turn_of(t.s("agent"), t.so("transcript").map(Path::new), t.s("session"), &cwd_of(t), false);
    crate::agents::helpers::still_at_work(&crate::flow::task::h(t), t.at("link").s("pane"), t.s("agent"), turn.as_ref(), t.i("startedAgentAt"))
}
/// The lines of `autopilot show` that name the tasks of yours it may move on now, by the command that does it.
pub fn shown(co: &Co, ap: &Obj, board: &[Obj], tag: &dyn Fn(&str) -> String) -> Vec<String> {
    if !answers(co) { return vec![]; }
    let of = |cmd: &str, stage: &str| board.iter().filter(|t| t.s("stage") == stage && !super::care::may_look_after(ap, t) && refusal(co, ap, cmd, t, false, "-").is_none()).cloned().collect::<Vec<Obj>>();
    let mut out = vec![];
    let finish: Vec<String> = of("finish", "working").iter().map(|t| format!("{}{}", tag(t.s("id")), if still_waits(t) { " (something it left running in the background has not ended: look first, it may be waiting for it)" } else { "" })).collect();
    if !finish.is_empty() { out.push(format!("The human's tasks stuck at Finishing ({ANSWER} yes: yours to move on with board finish <id>; look at each first, then tell the human in one line): {}", finish.join(", "))); }
    let retry: Vec<String> = of("retry", "failed").iter().map(|t| tag(t.s("id"))).collect();
    if !retry.is_empty() { out.push(format!("The human's tasks whose instructions the board could not send ({ANSWER} yes: yours to move on with board retry <id>, without words; then tell the human in one line): {}", retry.join(", "))); }
    out
}
