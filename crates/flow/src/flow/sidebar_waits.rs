//! The waiting list in herdr's sidebar (`board.sidebar agents`): one line per task this machine starts later, under
//! the Coordinator's entry. herdr has no rows of a plugin's own, only tokens on a pane's rows, and a row whose tokens
//! are all unset is not drawn: so the config block (extras/config.rs) adds rows `$wait1`…`$wait8`, and only the
//! Coordinator's pane is given values for them. Every other entry stays as it is. Its words are the board row's own
//! (shown/queue.rs `words`), cut to what fits: `⏳ ABC-7 starts 14:25 · 5B re-review`, the time before the title as
//! herdr cuts a row at its end. Sorted by when each starts. Written by whoever ticks, when a line changed, and again
//! every half minute: each write lives a minute and a half, so a herdr that restarted gets it back, and a list nobody
//! writes any more (the board and its keeper closed) goes by itself. With the setting at `default` nothing here runs.
use super::sidebar_entry::{task_name, CAP};
use crate::herdr::cli::{args, same_socket};
use crate::herdr::Herdr;
use crate::json::*;
use crate::shown::queue::{held, queued, waits_after, waits_disk, words, WAITING};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// The setting, and its value that changes the sidebar.
pub const SETTING: &str = "board.sidebar";
pub const AGENTS: &str = "agents";
/// How many lines the list has at most: the last one says how many more wait when there are more.
pub const ROWS: usize = 8;
/// The mark each line starts with.
pub const MARK: &str = "⏳";
const TTL_MS: &str = "90000";
const AGAIN_MS: i64 = 30_000;

/// Is the sidebar in its agents view? Read as the setting says now: `default` (or unset) is today's sidebar.
pub fn on() -> bool { crate::store::settings::lookup::setting(SETTING, None).as_str() == Some(AGENTS) }
/// The token of line `n` (1-based): `wait1`.
pub fn token(n: usize) -> String { format!("wait{n}") }

/// A task that waits to start by itself, not for you: for a free slot, other tasks, its run window or its usage window.
fn waits(r: &Obj) -> bool {
    queued(r) && r.s("state") != "blocked" && !r.at("usageWait").b("you") && !r.b("archivedAt")
}
/// When it starts, as far as the board knows: a time; a free slot at once (by its place); other tasks, last.
fn starts(r: &Obj, now: i64) -> (i64, i64) {
    let ls = r.at("limitStop");
    let at = [r.at("windowWait").i("opens"), r.at("usageWait").i("resets"), if held(r) { ls.i("opens").max(ls.i("resets")) } else { 0 }].into_iter().find(|x| *x > 0);
    match at {
        Some(t) => (t, 0),
        None if waits_after(r) => (i64::MAX, r.i("queuedAt")),
        None => (now, r.i("queuePlace").max(1) * 1000 + r.i("queuedAt") % 1000),
    }
}
/// What it waits for, short: `starts 14:25`, `continues 22:00`, `after ABC-7`, `usage resets 17:00`, `slot Q#2`.
pub fn when(r: &Obj) -> String {
    let w = words(r);
    let after_colon = |w: &str, head: &str| w.find(head).map(|i| w[i + head.len()..].to_string());
    if let Some(x) = w.strip_prefix("queued after ") { return format!("after {x}"); }
    if let Some(x) = after_colon(&w, "waiting for its window: ") { return x; }
    if let Some(x) = after_colon(&w, "waiting for the usage window: ") { return format!("usage {x}"); }
    if waits_disk(r) { return "disk space".into(); }
    if let Some(x) = w.strip_prefix(&format!("{WAITING}, ")) { return format!("slot {x}"); }
    if w == WAITING { return "next free slot".into(); }
    w
}
/// One line: `⏳ ABC-7 starts 14:25 · 5B re-review`, at most herdr's 80 characters.
pub fn line(r: &Obj) -> String {
    let name = task_name(r);
    let (tag, title) = name.split_once(' ').unwrap_or((name.as_str(), ""));
    let text = [format!("{MARK} {tag} {}", when(r)), title.to_string()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    let all: Vec<char> = text.chars().collect();
    if all.len() <= CAP { text } else { format!("{}…", all[..CAP - 1].iter().collect::<String>().trim_end()) }
}
/// The list of one herdr session, in the order the tasks start: at most `ROWS` lines, the last saying how many more.
pub fn lines(rows: &[Obj], socket: &str, now: i64) -> Vec<String> {
    let mut w: Vec<&Obj> = rows.iter().filter(|r| waits(r) && (r.at("link").s("socket").is_empty() || same_socket(r.at("link").s("socket"), socket))).collect();
    w.sort_by_key(|r| starts(r, now));
    let mut out: Vec<String> = w.iter().map(|r| line(r)).collect();
    if out.len() > ROWS { let more = out.len() - (ROWS - 1); out.truncate(ROWS - 1); out.push(format!("{MARK} +{more} more waiting")); }
    out
}
/// The args of the writes: each line's token, living a while; then the tokens of no line, taken off.
pub fn write_args(list: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut put, mut off) = (vec![], vec![]);
    for n in 1..=ROWS {
        match list.get(n - 1) { Some(l) => put.extend(["--token".to_string(), format!("{}={l}", token(n))]), None => off.extend(args(&["--clear-token", &token(n)])) }
    }
    if !put.is_empty() { put.extend(args(&["--ttl-ms", TTL_MS])); }
    (put, off)
}
fn write(socket: &str, pane: &str, list: &[String]) -> bool {
    let (api, (put, off)) = (Herdr::new(Some(socket.to_string())), write_args(list));
    (put.is_empty() || api.metadata(pane, &put).is_some()) && (off.is_empty() || api.metadata(pane, &off).is_some())
}
/// The pane the list is shown under: the main Coordinator's, else another coordinator's of this session.
fn pane_of(socket: &str) -> String {
    crate::coordinator::state::all(socket).into_iter().filter_map(crate::coordinator::state::get).map(|c| c.t("pane")).find(|p| !p.is_empty()).unwrap_or_default()
}
/// What this process last wrote to one session: the pane, the lines, when.
type Written = (String, Vec<String>, i64);
static LAST: LazyLock<Mutex<HashMap<String, Written>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Keeps the list current: a line changed or the Coordinator's pane moved, written at once; the same, again every
/// half minute. Off: what this process wrote is taken off once, and nothing else runs. Never fails.
pub fn tell_waits(rows: &[Obj], socket: &str, now: i64) {
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if !on() {
        if let Some((pane, _, _)) = last.remove(socket) { write(socket, &pane, &[]); }
        return;
    }
    let (pane, list) = (pane_of(socket), lines(rows, socket, now));
    let had = last.get(socket).cloned();
    if let Some((old, _, _)) = had.as_ref().filter(|(p, _, _)| *p != pane && !p.is_empty()) { write(socket, old, &[]); }
    if pane.is_empty() { last.remove(socket); return; }
    let same = had.as_ref().is_some_and(|(p, l, at)| *p == pane && *l == list && (list.is_empty() || now - at < AGAIN_MS));
    if same { return; }
    if write(socket, &pane, &list) { last.insert(socket.to_string(), (pane, list, now)); }
}
/// The rows of the config block that show the list (extras/config.rs), each line in the queue's colour where the theme
/// names it, as the board draws a waiting task.
pub fn rows_value(queue_hex: &str) -> String {
    (1..=ROWS).map(|n| if queue_hex.is_empty() { format!("[\"${}\"]", token(n)) } else { format!("[{{ token = \"${}\", fg = \"{queue_hex}\" }}]", token(n)) }).collect::<Vec<_>>().join(", ")
}
