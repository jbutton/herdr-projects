//! Your tasks in an autopilot turn (`autopilot.answerYours`, docs/autopilot.md). With `yes`, a wake's turn may `tell`
//! the agent of a task of yours in its area, on its own machine, while it waits with a question (stage `asks`, kind
//! `question`: never a permission prompt), and `describe` that task. It may do the same to one that waits at approval
//! after a board review that passed: the `tell` sends it back to work, and its next stop goes through the board review
//! again. With `no`, the built-in value, it may do neither. A task of yours is one no autopilot added (you did, or a
//! coordinator on your word) and that is not left to you. A chat-only task is never one: it rests at a question after
//! every turn of its conversation, and that conversation is yours (finish/chat_only.rs). One of yours that is stuck
//! through the board's own fault it may move on (moves.rs: `finish`, `retry`). Nothing else of yours opens to it:
//! approve, stop, archive and settings stay as allow.rs says. Each `tell`, `describe`, `finish` and `retry` of a wake's
//! turn on a task no autopilot added is kept on that task (`autopilotSent`), and `details <id>` shows it as autopilot's.
use super::asks::asks;
use super::care::in_area;
use super::record::{key_of, task_rec, words};
use crate::clock::{iso, now};
use crate::coordinator::co::Co;
use crate::json::*;
use crate::store::reviews::passed_review;
use crate::store::tasks::{find, update, Change};

/// The setting.
pub const ANSWER: &str = "autopilot.answerYours";
/// How many of autopilot's sends a task keeps, the newest.
const KEEP: usize = 20;
/// May it answer the questions of your tasks (`autopilot.answerYours yes`)?
pub fn answers(co: &Co) -> bool { words(co, ANSWER) == "yes" }
/// A task of yours in its area, on its own machine: no autopilot added it, it is not left to you, and it is no chat.
pub fn humans(co: &Co, ap: &Obj, t: &Obj) -> bool {
    in_area(co, t) && !t.b("host") && !t.at("autopilot").is_object() && !task_rec(ap, t.s("id")).is_some_and(|r| r.b("left")) && !crate::chat_only::is_chat(t)
}
/// May it `tell` (and `describe`) this task of yours now: the setting is on, and its agent waits with a question.
pub fn may_answer(co: &Co, ap: &Obj, t: &Obj) -> bool { answers(co) && humans(co, ap, t) && asks(t) }
/// It waits at approval, and its last board review passed (reviewed.rs reads it so too). No review, one that did not
/// pass, a plan to approve or a merge under way is not this.
pub fn passed_approval(t: &Obj) -> bool { !t.b("archivedAt") && t.s("stage") == "approval" && passed_review(t).is_some() }
/// May it send this task of yours back to work now, with `describe` and `tell`: the setting is on, and the task waits
/// at approval after a review that passed. Sending it back gives no yes: the work is reviewed again first.
pub fn may_send_back(co: &Co, ap: &Obj, t: &Obj) -> bool { answers(co) && humans(co, ap, t) && passed_approval(t) }
/// Does this wake's `tell` of the task send it back to work now? Then it is no chat (flow/chat.rs): a chat that changed
/// no code would put the task back at approval under the review it had, which judged the description it had before.
pub fn sends_back(co: &Co, id: &str) -> bool { find(id).is_ok_and(|t| may_send_back(co, &super::record::get(co), &t)) }
/// After one of these commands of an autopilot turn went through on a task no autopilot added: kept on the task.
pub fn keep(co: &Co, cmd: &str, id: &str, text: &str) {
    if !["tell", "describe", "finish", "retry"].contains(&cmd) { return; }
    let Ok(t) = find(id) else { return };
    if t.at("autopilot").is_object() { return; }
    let entry = json!({ "at": now(), "sent": cmd, "by": key_of(co), "name": co.name(), "text": text.trim() });
    let _ = update(t.s("id"), |t| {
        let mut all = t.arr("autopilotSent").to_vec();
        all.push(entry.clone());
        let from = all.len().saturating_sub(KEEP);
        t.put("autopilotSent", all[from..].to_vec());
        Ok(Change::Write)
    });
}
/// What autopilot sent the task, for `details`, oldest first: when, whose autopilot, which command and its words.
/// Null when it sent nothing.
pub fn sent(t: &Obj) -> Value {
    let all = t.arr("autopilotSent");
    if all.is_empty() { return Value::Null; }
    all.iter().map(|e| json!({ "at": iso(e.i("at")), "by": format!("the {}'s autopilot", e.s("name")), "sent": e.at("sent"), "words": e.at("text") })).collect::<Vec<_>>().into()
}
/// When it may `tell` or `describe` a task of the human's, and what never opens to it.
const WHILE: &str = "only while its agent waits with a question, or while it waits at approval after a review that passed, to send it back to work";
const NEVER: &str = "never at a permission prompt";
/// The rule a refused `tell` or `describe` of a task of yours names, with the setting that would allow it.
pub fn rule(what: &str) -> String { format!("It may {what} a task of the human's {WHILE} ({ANSWER} yes would allow it); {NEVER}.") }
/// The same rule, with the setting on: the task is in no state it may touch now.
pub fn when(what: &str) -> String { format!("It may {what} a task of the human's {WHILE}; {NEVER}.") }
/// The part of the rule a task of yours it looks after (one it started) is refused by at approval: its questions it
/// answers whatever the setting says.
pub fn back_rule() -> String { format!("To send a task of the human's back to work while it waits at approval after a review that passed, {ANSWER} yes would allow it.") }
