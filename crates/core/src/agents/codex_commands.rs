//! Commands a Codex agent left running (its unified exec), read from its saved conversation. A call that returns before
//! its command ends gives a result with a `session_id` and no `exit_code`; the command's end is a completed
//! `CommandExecution` item with that number as its `process_id`, written also after the turn has ended. That end starts
//! no turn (seen with Codex 0.173.0), so the board looks at the turn again by itself (finish/helpers_due.rs).
use super::helpers::lines_with;
use super::read_turn::when;
use crate::herdr::{busy::agent_runs, Herdr};
use crate::json::*;
use std::path::Path;

/// Does a command this Codex agent left running still run? Its conversation says one was left, and the agent has such a
/// process: an end that was never written holds nothing.
pub fn at_work(api: &Herdr, pane: &str, kind: &str, file: Option<&Path>, since: i64) -> bool {
    kind == "codex" && file.is_some_and(|f| !left(f, since).is_empty()) && agent_runs(api, pane)
}
/// The commands left running whose end is not in the conversation, by their number. One started before `since` (the start
/// of the program now running) went with the program before it. The end may be written before the result that names the
/// command (a script that waited on something else meanwhile), so an end anywhere in the file counts.
pub fn left(file: &Path, since: i64) -> Vec<String> {
    let lines = lines_with(file, &["session_id", "Process running with session ID", "CommandExecution"]);
    let (mut ended, mut printed): (Vec<String>, Vec<String>) = (vec![], vec![]);
    for (_, e) in &lines {
        let i = e.at("payload").at("item");
        if e.at("payload").s("type") == "item_completed" && i.s("type") == "CommandExecution" { ended.push(i.t("process_id")); printed.push(i.t("aggregated_output")); }
    }
    let mut out: Vec<String> = vec![];
    for (_, e) in lines.iter().filter(|(_, e)| e.at("payload").s("type").ends_with("call_output") && when(e.at("timestamp")) >= since) {
        for (id, over) in results(e.at("payload"), &printed) {
            if over { ended.push(id); } else if !out.contains(&id) { out.push(id); }
        }
    }
    out.retain(|id| !ended.contains(id));
    out
}
/// The commands' results in one call's output: each one's number, and whether it says the command has ended. A script
/// prints its results as JSON, several to a call, each a text of its own or a line of one. What a command printed
/// itself (`printed`) is no result, whatever it looks like.
fn results(call: &Value, printed: &[String]) -> Vec<(String, bool)> {
    // Without scripts, a result is plain text: what it says of the command stands above the command's own output.
    if let Value::String(s) = call.at("output") {
        let head = s.lines().take_while(|l| *l != "Output:");
        return head.filter_map(|l| l.strip_prefix("Process running with session ID ")).map(|id| (id.trim().to_string(), false)).collect();
    }
    let mut out = vec![];
    for t in call.arr("output").iter().map(|b| b.t("text")) {
        let pieces: Vec<&str> = if serde_json::from_str::<Value>(&t).is_ok() { vec![t.trim()] } else { t.lines().map(str::trim).collect() };
        for p in pieces.into_iter().filter(|p| p.contains("session_id") && !printed.iter().any(|o| o.contains(p))) {
            if let Ok(v) = serde_json::from_str::<Value>(p) { collect(&v, &mut out); }
        }
    }
    out
}
/// The results in a value a script printed: itself, or in a list or an object it made of several.
fn collect(v: &Value, out: &mut Vec<(String, bool)>) {
    if v.at("session_id").is_number() && v.at("wall_time_seconds").is_number() && v.b("chunk_id") { out.push((v.t("session_id"), v.at("exit_code").is_number())); return; }
    match v { Value::Array(a) => a.iter().for_each(|x| collect(x, out)), Value::Object(o) => o.values().for_each(|x| collect(x, out)), _ => {} }
}
