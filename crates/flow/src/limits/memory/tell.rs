//! Telling the one that started a process that it was ended for its memory, once: the agent in its terminal while the
//! task works, the reviewer in its own while it reviews. What the repo's setup or check started is said in that step's
//! output when it fails. An agent at rest is not woken for it (that would end the review under way): it is told when
//! the task works again.
use super::record::{take_untold, untake};
use super::whose::Role;
use super::words::told;
use crate::flow::task::h;
use crate::json::*;
use crate::runner::runner_alive;
use crate::store::inbox::queue_text;
use crate::store::retries::waiting_of;
use crate::store::tasks::Task;
use crate::submit::{hand, note_sent};

/// Tell what is owed, where it can be told now.
pub fn owed(t: &Task) {
    let id = t.s("id");
    if !t.at("memory").arr("ended").iter().any(|e| !e.b("told")) { return; }
    if t.s("stage") == "reviewing" {
        let pane = t.at("link").at("reviewer").s("pane");
        if pane.is_empty() { return; }
        let those = take_untold(id, &[Role::Reviewer]);
        if !those.is_empty() && hand(&h(t), pane, &told(&those)).is_err() { untake(id, &those); }
        return;
    }
    // A runner still starts the agent: it is given its task first. One that waits out its provider's error is not woken.
    if t.s("stage") != "working" || runner_alive(t) || waiting_of(t).is_some() { return; }
    let _ = take_untold(id, &[Role::Reviewer]); // that review is over
    let those = take_untold(id, &[Role::Agent, Role::Left, Role::Setup, Role::Check]);
    if those.is_empty() { return; }
    let words = told(&those);
    match hand(&h(t), t.at("link").s("pane"), &words) {
        Ok(mark) => note_sent(id, mark, &words, false),
        // It shows a dialog: it reads this once that is answered.
        Err(e) if e.code == "agent_blocked" || e.code == "agent_not_ready" => { if queue_text(id, &words, Obj::new()).is_err() { untake(id, &those); } }
        Err(_) => untake(id, &those),
    }
}
/// The output of the repo's setup or check that failed, with what of it was ended for its memory: whoever reads the
/// failure, the agent it goes back to or you, reads why.
pub fn with_ended(id: &str, out: &str) -> String {
    let those = take_untold(id, &[Role::Setup, Role::Check]);
    if those.is_empty() { out.to_string() } else { format!("{out}\n\n{}", told(&those)) }
}
