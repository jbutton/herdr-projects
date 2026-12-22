//! What is said of `limit.memory`: to the agent, on the row, at the stop, and in `details`.
use super::record::run_of;
use super::TIMES;
use crate::json::*;
use crate::memory::say;
use crate::store::settings::{lookup::setting_text, memory_size::bytes};
use crate::store::tasks::Task;

/// The event `board.notify` is told (`HERDR_PROJECTS_EVENT`).
pub const EVENT: &str = "memory limit";
fn size(e: &Value, k: &str) -> String { say(e.at(k).as_u64().unwrap_or(0)) }

/// A command line made short, for a row: its words but the flags, a path by its last part (`python3 …/pytest …/test_a.py`).
pub fn named(line: &str) -> String {
    let base = |w: &str| w.trim_end_matches('/').rsplit('/').next().unwrap_or(w).to_string();
    let short: Vec<String> = line.split_whitespace().enumerate().filter(|(i, w)| *i == 0 || !w.starts_with('-')).map(|(i, w)| if i > 0 && w.contains('/') { format!("…/{}", base(w)) } else { base(w) }).collect();
    let s = short.join(" ");
    if s.chars().count() > NAME { format!("{}…", s.chars().take(NAME - 1).collect::<String>().trim_end()) } else { s }
}
const NAME: usize = 60;

/// What the one that started them is told.
pub fn told(those: &[Value]) -> String {
    let who = |e: &Value| match e.s("role") { "agent" | "reviewer" => "a program you started", "setup" => "a program of the repo's setup", "check" => "a program of the repo's check", _ => "a program this task started" };
    let one = |e: &Value| format!("The board {} {}, because it took too much memory: `{}` held {}, and one process of this task may hold at most {} (limit.memory).", if e.b("left") { "tried to end" } else { "ended" }, who(e), e.s("line"), size(e, "held"), size(e, "limit"));
    format!("{}\nNothing else was stopped, and your task goes on. Find what makes it grow without end (a loop, a recursion, something read in whole) before you run it again: the same command ended {TIMES} times in one run stops the task.", those.iter().map(one).collect::<Vec<_>>().join("\n"))
}
/// The row's words, before what the task is doing: its agent's own program over the limit, or what was last ended in this run.
pub fn row_line(t: &Task) -> String {
    let m = t.at("memory");
    if m.at("own").is_object() { let o = m.at("own"); return format!("{} itself holds {}, over {}", o.s("name"), size(o, "held"), size(o, "limit")); }
    if m.arr("ended").is_empty() { return String::new(); }
    let run = run_of(t);
    let now: Vec<&Value> = m.arr("ended").iter().filter(|e| e.s("run") == run).collect();
    let Some(last) = now.last() else { return String::new() };
    let times = now.iter().filter(|e| e.s("cmd") == last.s("cmd")).count();
    format!("{} {} at {}{}", if last.b("left") { "Could not end" } else { "Ended" }, last.s("name"), size(last, "held"), if times > 1 { format!(", {times} times") } else { String::new() })
}
/// The line of a task it stopped.
pub fn stop_line(ls: &Obj) -> String { format!("stopped at its {} memory limit: {} passed it {} times", limit_of(&ls.t("limit")), ls.s("name"), ls.i("times")) }
fn limit_of(kept: &str) -> String { bytes(kept).map(say).unwrap_or_else(|| kept.into()) }
/// What it had come to when it stopped.
pub fn used_say(ls: &Value) -> String { format!("the last time at {}", say(ls.f("used") as u64)) }
/// What the stopped agent is told when it carries on.
pub fn carry_words(ls: &Value, raised: bool, t: &Obj) -> String {
    format!("The board stopped you because `{}` was ended {} times for holding more than {} of memory (limit.memory).{} {}: find what makes it grow without end before you run it again, and continue the task where you left off.", ls.s("name"), ls.i("times"), limit_of(ls.s("limit")), crate::stop_hold::yours::ended_words(t), if raised { "The limit was raised" } else { "The human said to carry on" })
}
/// `board.notify` has not been told of the last one yet.
pub fn untold(t: &Obj) -> bool { t.at("memory").b("news") && !t.b("archivedAt") }
/// For `details`: the limit as set and what it is here, each process that was ended, and the agent's own over it.
pub fn detail(t: &Task) -> Value {
    let kept = setting_text("limit.memory", Some(t));
    let mut out = obj(json!({ "limit": kept, "is": bytes(&kept).map(say) }));
    let one = |e: &Value| json!({ "name": e.at("name"), "command": e.at("line"), "startedBy": e.at("role"), "held": size(e, "held"), "limit": size(e, "limit"), "at": crate::clock::iso(e.i("at")), "wouldNotEnd": e.b("left") });
    let ended: Vec<Value> = t.at("memory").arr("ended").iter().map(one).collect();
    if !ended.is_empty() { out.put("ended", ended); }
    if t.at("memory").at("own").is_object() { let o = t.at("memory").at("own"); out.put("own", json!({ "name": o.at("name"), "held": size(o, "held"), "limit": size(o, "limit"), "at": crate::clock::iso(o.i("at")) })); }
    let line = row_line(t);
    if !line.is_empty() { out.put("line", line); }
    Value::Object(out)
}
