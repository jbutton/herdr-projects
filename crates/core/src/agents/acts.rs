//! What was done to a program in its own box, read from its whole saved conversation, oldest first: every message a
//! person sent it, a shell line or a command typed there, and a turn stopped by hand. Never only the end of the file:
//! one long turn writes more than any part of it that the other readers look at (whose.rs, talk.rs), and a thing done
//! before it must still be seen. Who typed a message (you, or the board for you) is not said here (store/said_by.rs).
use super::prompts::words;
use super::read_turn::when;
use super::talk::unwrap_paste;
use super::talk_commands::{claude_markup, is_stop, Markup};
use crate::json::*;
use std::collections::HashSet;
use std::io::BufRead;
use std::path::Path;

/// One thing done: its words ("" for a stop) and when it went in.
#[derive(Clone, Debug, PartialEq)]
pub struct Act { pub text: String, pub at: i64, pub stop: bool }
fn said(text: &str, at: i64) -> Option<Act> { let text = unwrap_paste(text); (!text.is_empty()).then_some(Act { text, at, stop: false }) }
fn stopped(at: i64) -> Option<Act> { Some(Act { text: String::new(), at, stop: true }) }

/// Everything done, or None where nothing can be read (no file, or a program whose file the board cannot read).
/// The file is read line by line and only the lines that can hold such a thing are parsed.
pub fn acts(kind: &str, file: &Path) -> Option<Vec<Act>> {
    let holds: fn(&str) -> bool = match kind {
        // A tool's result is a `user` entry too, and the long ones are those: left out by its type, which a text that
        // quotes it cannot have (its quotes are escaped there).
        "claude" => |l| l.contains("queued_command") || l.contains("<command-name>") || (l.contains("\"user\"") && (!l.contains("\"type\":\"tool_result\"") && !l.contains("\"type\": \"tool_result\"") || l.contains("[Request interrupted by user"))),
        "codex" => |l| ["user_message", "UserMessage", "turn_aborted", "\"user\""].iter().any(|w| l.contains(w)),
        "pi" => |l| l.contains("\"user\"") || l.contains("\"aborted\""),
        _ => return None,
    };
    let mut lines = std::io::BufReader::new(std::fs::File::open(file).ok()?);
    let (mut rows, mut buf) = (vec![], vec![]);
    loop {
        buf.clear();
        if lines.read_until(b'\n', &mut buf).ok()? == 0 { break; }
        let l = String::from_utf8_lossy(&buf);
        if holds(&l) { if let Ok(v) = serde_json::from_str::<Value>(&l) { rows.push(v); } }
    }
    Some(match kind { "claude" => claude(&rows), "codex" => codex(&rows), _ => rows.iter().filter_map(pi).collect() })
}
/// Claude Code. A prompt without the mark of a submitted one (`promptSource`) is the program's own only where entries
/// of that same version carry the mark. A shell line (`! …`) and a command (`/login`) never carry it.
fn claude(rows: &[Value]) -> Vec<Act> {
    let marks: HashSet<String> = rows.iter().filter(|e| e.s("type") == "user" && e.b("promptSource")).map(|e| e.t("version")).collect();
    rows.iter().filter_map(|e| {
        if e.b("isSidechain") || e.b("isMeta") || e.b("isCompactSummary") { return None; }
        let (a, at) = (e.at("attachment"), when(e.at("timestamp")));
        let (text, own) = match e.s("type") {
            "attachment" if a.s("type") == "queued_command" => (words(a.at("prompt")), !["", "prompt"].contains(&a.s("commandMode")) || !["", "human"].contains(&a.at("origin").s("kind"))),
            "user" => (words(e.at("message").at("content")), if e.at("origin").b("kind") { e.at("origin").s("kind") != "human" } else { !e.b("promptSource") && marks.contains(&e.t("version")) }),
            "system" if e.s("subtype") == "local_command" => (e.t("content"), true), // a command's outcome, or the command
            _ => return None,
        };
        if is_stop(&text) { return stopped(at); }
        if e.at("origin").b("kind") && e.at("origin").s("kind") != "human" { return None; }
        match claude_markup(&text) {
            Some(Markup::Typed { line, .. }) => if text.contains("<command-name>") || text.contains("<bash-input>") { said(&line, at) } else { None },
            Some(_) => None,
            None => if own || text.contains("<task-notification>") { None } else { said(&text, at) },
        }
    }).collect()
}
/// Codex: an event of its own for each, which may stand there twice in two shapes. In a file without such events, the
/// model's input.
fn codex(rows: &[Value]) -> Vec<Act> {
    let text = |c: &Value| c.as_array().map(|a| a.iter().map(|x| x.t("text")).collect::<String>()).unwrap_or_else(|| text(c));
    let one = |e: &Value| {
        let (p, at) = (e.at("payload"), when(e.at("timestamp")));
        match (e.s("type"), p.s("type")) {
            ("event_msg", "user_message") => said(&p.t("message"), at),
            ("event_msg", "item_completed") if p.at("item").s("type") == "UserMessage" => said(&text(p.at("item").at("content")), at),
            ("event_msg", "turn_aborted") if ["", "interrupted"].contains(&p.s("reason")) => stopped(at),
            _ => None,
        }
    };
    let mut out: Vec<Act> = vec![];
    for a in rows.iter().filter_map(one) { if !out.last().is_some_and(|l| l.text == a.text && l.stop == a.stop && (a.at - l.at).abs() < 2000) { out.push(a); } }
    if out.iter().any(|a| !a.stop) { return out; }
    out.extend(rows.iter().filter(|e| e.s("type") == "response_item" && e.at("payload").s("type") == "message" && e.at("payload").s("role") == "user").filter_map(|e| said(&text(e.at("payload").at("content")), when(e.at("timestamp")))));
    out
}
fn pi(e: &Value) -> Option<Act> {
    let (m, at) = (e.at("message"), when(e.at("timestamp")));
    if e.s("type") != "message" { return None; }
    if m.s("role") == "assistant" && m.s("stopReason") == "aborted" { return stopped(at); }
    if m.s("role") == "user" { said(&words(m.at("content")), at) } else { None }
}
