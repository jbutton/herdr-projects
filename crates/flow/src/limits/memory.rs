//! `limit.memory`: the most memory one process of a task may hold (docs/limits.md#memory). While a task may have something
//! running, also while it waits for you, this user's processes are measured every few seconds, read from the system with no program started. Only
//! when one is over a limit is it asked whose it is (memory/whose.rs): a task's is ended with what it started, told to
//! its agent (memory/tell.rs) and noted on the task (memory/record.rs); the agent's own program is only named. The
//! same command ended three times in one run stops the task, as at the other limits.
pub mod record;
pub mod tell;
pub mod whose;
pub mod words;

use super::reached::{stop_at, StopHow};
use crate::herdr::{cli::fake, procs::command};
use crate::json::*;
use crate::leftovers::procs::{end_seen, family::{seen, still, Proc}, mine};
use crate::memory::held;
use crate::runner::runner_alive;
use crate::store::files::RUNNER_STAGES;
use crate::store::settings::{lookup::setting_text, memory_size::{bytes, spell}};
use crate::store::tasks::{get, list, ListOpts, Task};
use record::Ended;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use whose::{Role, Whose};

/// How often the processes are measured: growth of 40 GB a minute was seen.
pub const EVERY_MS: u64 = 5000;
/// So many times one command is ended in one run before the task stops.
pub const TIMES: usize = 3;
/// How long a process that is none of these tasks' is not asked about again.
const JUDGED_MS: i64 = 30_000;

/// Look every few seconds, in a thread of its own: a tick held up by git or GitHub does not hold this up. Once a process.
pub fn watch() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| { let _ = std::thread::Builder::new().name("memory".into()).spawn(|| loop {
        let _ = std::panic::catch_unwind(look); // one look that fails is not the last
        std::thread::sleep(std::time::Duration::from_millis(EVERY_MS));
    }); });
}

/// A process that holds more than the lowest limit.
#[derive(Clone)]
struct Big { proc: Proc, held: u64 }
fn over(least: u64) -> Vec<Big> {
    // Measured, then named, then measured again: the size is that of the process the name means.
    let real = mine().into_iter().filter(|p| held(*p).is_some_and(|h| h > least)).filter_map(seen).filter_map(|proc| held(proc.pid).filter(|h| *h > least).map(|held| Big { proc, held }));
    let made = fake().map(|f| f.held()).unwrap_or_default().into_iter().filter(|(_, h)| *h > least).filter_map(|(p, held)| seen(p as i32).map(|proc| Big { proc, held }));
    real.chain(made).collect()
}
/// May the task have something running? Not before its agent is put on it, nor once it is done or archived. One that
/// waits for you may: what its agent left running goes on without it.
fn may_run(t: &Task) -> bool {
    !t.b("archivedAt") && !t.b("host") && (runner_alive(t) || !["todo", "progress", "queued", "after", "done"].contains(&t.s("stage")))
}
/// Is a run under way, which a third time stops? A task that waits for you is stopped already, and keeps its question.
fn under_way(t: &Task) -> bool { t.s("stage") == "working" || RUNNER_STAGES.contains(&t.s("stage")) }
/// Processes that are none of these tasks', until when: one of yours over the limit (a virtual machine) is not asked
/// about at every look.
static JUDGED: LazyLock<Mutex<HashMap<(Proc, String), i64>>> = LazyLock::new(Default::default);

/// One look at every task that may have something running.
pub fn look() {
    let tasks: Vec<Task> = list(ListOpts { attempts: true, ..Default::default() }).into_iter().filter(may_run).collect();
    if tasks.is_empty() { return; }
    for t in &tasks { tell::owed(t); }
    let limits: Vec<Option<u64>> = tasks.iter().map(|t| bytes(&setting_text("limit.memory", Some(t)))).collect();
    let big = limits.iter().flatten().min().map(|least| over(*least)).unwrap_or_default();
    let now = crate::clock::now();
    JUDGED.lock().unwrap().retain(|_, until| *until > now && *until <= now + JUDGED_MS);
    for (t, limit) in tasks.iter().zip(limits) {
        let mine: Vec<&Big> = big.iter().filter(|b| limit.is_some_and(|l| b.held > l)).collect();
        record::own_no_longer(t, &mine.iter().map(|b| &b.proc).collect::<Vec<_>>());
        let asked: Vec<&Big> = mine.into_iter().filter(|b| !JUDGED.lock().unwrap().contains_key(&(b.proc.clone(), t.t("id")))).collect();
        if let (Some(limit), false) = (limit, asked.is_empty()) { judge(t, limit, &asked, now); }
    }
}
/// The processes over the task's limit: each of its own is ended, with what it started.
fn judge(t: &Task, limit: u64, big: &[&Big], now: i64) {
    let whose = Whose::of(t);
    let groups: Vec<(&Big, Role, Vec<Proc>)> = big.iter().filter_map(|b| match whose.role(b.proc.pid) {
        Some((role, false)) => Some((*b, role, whose.group(&b.proc))),
        Some((role, true)) => { record::own_over(t, role, &b.proc, b.held, limit); None }
        None => { if whose.sure { JUDGED.lock().unwrap().insert((b.proc.clone(), t.t("id")), now + JUDGED_MS); } None }
    }).collect();
    for (i, (b, role, group)) in groups.iter().enumerate() {
        // Started by another that is over it too: ended with that one.
        if groups.iter().enumerate().any(|(j, (_, _, g))| j != i && g[1..].contains(&b.proc)) { continue; }
        if end_one(t.s("id"), limit, b, *role, group) { return; }
    }
}
/// Noted on the task first, so that a check that fails for it finds the reason there; then ended.
/// Did it stop the task?
fn end_one(id: &str, limit: u64, b: &Big, role: Role, group: &[Proc]) -> bool {
    let pid = b.proc.pid;
    let Some(line) = command(pid as i64).filter(|_| still(&b.proc)) else { return false };
    let name = words::named(&line);
    let times = record::ended(id, &Ended { proc: &b.proc, line: &line, name: &name, held: b.held, limit, role });
    let left = end_seen(group);
    crate::hook::log(&format!("memory: {id}: {name} (pid {pid}) held {}, over {}: {}", crate::memory::say(b.held), crate::memory::say(limit), if left.contains(&pid) { "it would not end" } else { "ended" }));
    let Some(times) = times else { return false }; // noted at an earlier look, and only now gone (or still there)
    if left.contains(&pid) { record::would_not_end(id, &b.proc); }
    let Some(t) = get(id) else { return false };
    if times < TIMES || !under_way(&t) { tell::owed(&t); crate::flow::sidebar::tell_sidebar(&t); return false; }
    let role = if t.s("stage") == "reviewing" { "reviewer" } else { "agent" };
    stop_at(id, "memory", &spell(limit), b.held as f64, StopHow { role: role.into(), extra: obj(json!({ "name": name, "times": times })), ..Default::default() });
    record::all_told(id); // the stop says it, and so do the words that carry the task on
    true
}
