//! A turn that ended while a helper was at work is looked at again once that helper ends by the clock alone: a Claude
//! Code Monitor that is not persistent ends at its own timeout, and its expiry is not always written, so no new turn
//! would come to say so (agents/helpers.rs `ends_by_clock`). The same for a command a Codex agent left running: its end
//! starts no turn (agents/codex_commands.rs), so while one runs it is looked for every
//! `LOOK_MS`. The look at the turn is a turn-end report of the board's own, which the finish runner judges as it judges
//! the agent's. Run by whoever ticks, beside the limits'.
use crate::agents::{codex_commands::at_work, helpers::ends_by_clock, installed::file_for, read_turn::Turn};
use crate::herdr::Herdr;
use crate::json::*;
use crate::runner::{runner_alive, spawn_runner};
use crate::store::marks::pending_events;
use crate::store::repos::cwd_of;
use crate::store::tasks::{update_wait, Change, Task};
use std::path::Path;

/// On the task: when to look at its turn again.
pub const KEY: &str = "helpersDue";
/// How often a command a Codex agent left running is looked for.
pub const LOOK_MS: i64 = 15_000;
/// Its turn ended with helpers at work: when to look again, if nothing else would say that they ended.
pub fn next(api: &Herdr, t: &Task, turn: Option<&Turn>) -> Option<i64> {
    let (kind, since) = (t.s("agent"), t.i("startedAgentAt"));
    if at_work(api, t.at("link").s("pane"), kind, turn.and_then(|x| x.file.as_deref()), since) { return Some(crate::clock::now() + LOOK_MS); }
    ends_by_clock(kind, turn, since)
}
pub fn note(t: &mut Task, due: Option<i64>) { if let Some(at) = due { t.put(KEY, at); } else { t.del(KEY); } }
/// A command this Codex task's agent left running still runs.
fn command_runs(r: &Obj) -> bool {
    r.s("agent") == "codex" && at_work(&crate::flow::task::h(r), r.at("link").s("pane"), "codex", file_for("codex", r.so("transcript").map(Path::new), r.s("session"), &cwd_of(r)).as_deref(), r.i("startedAgentAt"))
}
/// Each working task whose time came gets its turn looked at again.
pub fn due_tick(rows: &[Obj], now: i64) {
    for r in rows.iter().filter(|r| r.b(KEY) && r.i(KEY) <= now && r.s("stage") == "working" && !runner_alive(r)) {
        let (mut go, runs) = (false, command_runs(r));
        let _ = update_wait(r.s("id"), 2000, |t| {
            if !t.b(KEY) || t.i(KEY) > now || runner_alive(t) { return Ok(Change::Keep); }
            if runs && t.s("stage") == "working" { t.put(KEY, now + LOOK_MS); return Ok(Change::Write); }
            t.del(KEY);
            go = t.s("stage") == "working" && !t.b("archivedAt");
            if !go { return Ok(Change::Write); }
            let seq = t.i("eventSeq") + 1;
            t.put("eventSeq", seq);
            let mut events = pending_events(t);
            events.push(json!({ "at": now, "role": "agent", "round": 0, "session": t.t("session"), "file": t.t("transcript"), "error": "", "side": false, "due": true, "n": seq }));
            t.put("events", events);
            Ok(Change::Write)
        });
        if go { spawn_runner("finish", r.s("id"), &[]); }
    }
}
