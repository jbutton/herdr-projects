//! A coordinator in herdr's sidebar: named as the board names it (`Coordinator`, `vm-str coordinator`), standing as the
//! line above the board's box says, with its last message under it. While its last message asks you (look_live.rs) it
//! says `asks you`, as a task's pane does, with the question under it. At rest with today's wakes used, it says that
//! none is left, with when the next can come and what waits for it (autopilot/spent.rs). herdr names its pane after the
//! agent's inner name (`sw-coordinator`) and reads a finished turn as `done`: the board says its name and `idle`.
//! Written by whoever ticks, and only when a word changed.
use super::co::Co;
use super::look::look;
use super::state::get;
use crate::autopilot::spent;
use crate::flow::sidebar::tell_pane;
use crate::flow::sidebar_entry::named_coordinator_entry;
use crate::herdr::cli::socket_exists;
use crate::status_words::coordinator_stands;
use crate::store::marks::due;
use crate::json::*;

pub fn tell_sidebar(co: impl Into<Co>) {
    let co = co.into();
    let Some(c) = get(&co) else { return };
    if !c.b("pane") || !socket_exists(&co.socket) || !due(&co.mark("coordinator-sidebar"), 2000) { return; }
    let v = look(&co);
    if !v.pane.is_empty() && v.status.is_some() {
        let rests = v.state == "idle" && v.error.is_empty();
        let (stands, said) = if rests && !v.asks.is_empty() { (coordinator_stands("blocked", ""), v.asks.clone()) }
            else if let Some(line) = rests.then(|| spent::told(&co, crate::clock::now())).flatten() { (spent::NONE_LEFT.to_string(), line) }
            else { (coordinator_stands(&v.state, &v.error), if v.error.is_empty() { v.said.clone() } else { v.error.clone() }) };
        tell_pane(&co.socket, &v.pane, &named_coordinator_entry(&co.name(), &stands, v.queue, &said), &v.agent);
    }
}
