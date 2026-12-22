//! What a task keeps of `limit.memory`: `memory: { ended: [{ cmd, name, line, pid, born, held, limit, role, run, at,
//! told, left }], own: { … }, news }`. `cmd` tells the command, its whole line, from others, `run` the stretch of work it
//! was ended in, `told` that its agent heard of it, `left` that it would not end; `own` is the agent's own program over
//! the limit, while it is; `news`: `board.notify` has not been told yet.
use super::whose::Role;
use crate::clock::now;
use crate::json::*;
use crate::leftovers::procs::family::Proc;
use crate::store::runs::{run_began, run_role};
use crate::store::tasks::{one_line, update_wait, Change, Task};

/// So many of them are kept, the newest.
const KEPT: usize = 20;
/// One process that was over the limit: `name` is its command made short, `line` the whole of it.
pub struct Ended<'a> { pub proc: &'a Proc, pub line: &'a str, pub name: &'a str, pub held: u64, pub limit: u64, pub role: Role }

/// The run the task is in: the agent's or the reviewer's, else the board's own step.
pub fn run_of(t: &Task) -> String {
    match run_role(t) { "" => format!("{}:{}", t.s("stage"), t.i("at")), role => format!("{role}:{}", run_began(t)) }
}
/// The command as the same one is known again: the whole of its line, but for what a build names anew each time
/// (cargo's `tests-3f9a2c41d07b5e68`, Go's `go-build2817364/`).
pub fn same_command(line: &str) -> String {
    let line = crate::re!(r"-[0-9a-f]{16}\b").replace_all(line, "").into_owned();
    crate::re!(r"\bgo-build\d+/").replace_all(&line, "go-build/").split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Its key on the task: short, however long the line is.
fn key(line: &str) -> String { sha1_smol::Sha1::from(same_command(line)).digest().to_string()[..16].to_string() }
fn is(e: &Value, p: &Proc) -> bool { e.i("pid") == p.pid as i64 && e.s("born") == p.born }
fn change(id: &str, f: impl FnOnce(&mut Task) -> bool) { let _ = update_wait(id, 10000, |t| Ok(if f(t) { Change::Write } else { Change::Keep })); }
fn edit(t: &mut Task, f: impl Fn(&mut Obj)) {
    let all: Vec<Value> = t.at("memory").arr("ended").iter().map(|e| { let mut e = e.as_object().cloned().unwrap_or_default(); f(&mut e); Value::Object(e) }).collect();
    t.obj_mut("memory").put("ended", all);
}

/// Note a process that is ended now. How often that command was, in this run; None: this very process is noted already.
pub fn ended(id: &str, e: &Ended) -> Option<usize> {
    let mut times = None;
    change(id, |t| {
        if t.at("memory").arr("ended").iter().any(|x| is(x, e.proc)) { return false; }
        let (cmd, run) = (key(e.line), run_of(t));
        let mut all = t.at("memory").arr("ended").to_vec();
        all.push(json!({ "cmd": cmd, "name": e.name, "line": one_line(e.line, 300), "pid": e.proc.pid, "born": e.proc.born, "held": e.held, "limit": e.limit, "role": e.role.name(), "run": run, "at": now() }));
        let n = all.iter().filter(|x| x.s("cmd") == cmd && x.s("run") == run).count();
        times = Some(n);
        let all = all.split_off(all.len().saturating_sub(KEPT));
        let m = t.obj_mut("memory");
        m.put("ended", all);
        if n <= super::TIMES { m.put("news", true); } // one that something starts again and again while the task waits is said no more
        true
    });
    times
}
pub fn would_not_end(id: &str, p: &Proc) { change(id, |t| { edit(t, |e| if e.i("pid") == p.pid as i64 && e.s("born") == p.born { e.put("left", true); }); true }); }
/// The agent's own program is over the limit: noted once, while it is.
pub fn own_over(t: &Task, role: Role, p: &Proc, held: u64, limit: u64) {
    if is(t.at("memory").at("own"), p) { return; }
    let name = if role == Role::Reviewer { t.at("link").at("reviewer").t("kind") } else { t.t("agent") };
    change(t.s("id"), |t| {
        let m = t.obj_mut("memory");
        m.put("own", json!({ "name": name, "role": role.name(), "pid": p.pid, "born": p.born, "held": held, "limit": limit, "at": now() }));
        m.put("news", true);
        true
    });
}
/// None of the processes over the limit now is the one noted as the agent's own: it is not said any more.
pub fn own_no_longer(t: &Task, over: &[&Proc]) {
    let own = t.at("memory").at("own");
    if !own.is_object() || over.iter().any(|p| is(own, p)) { return; }
    change(t.s("id"), |t| { t.obj_mut("memory").del("own"); true });
}
/// Those its agent was not told of yet, of the roles `of`: marked as told and given back.
pub fn take_untold(id: &str, of: &[Role]) -> Vec<Value> {
    let mut out = vec![];
    let owed = |e: &Value| !e.b("told") && of.iter().any(|r| r.name() == e.s("role"));
    change(id, |t| {
        out = t.at("memory").arr("ended").iter().filter(|e| owed(e)).cloned().collect();
        if out.is_empty() { return false; }
        edit(t, |e| if owed(&Value::Object(e.clone())) { e.put("told", true); });
        true
    });
    out
}
/// They could not be told after all: they are owed again.
pub fn untake(id: &str, those: &[Value]) {
    change(id, |t| { edit(t, |e| if those.iter().any(|x| x.at("pid") == e.at("pid") && x.at("born") == e.at("born")) { e.put("told", false); }); true });
}
/// The task stopped for it: its line says it, and nothing more is owed to anybody.
pub fn all_told(id: &str) { change(id, |t| { edit(t, |e| { e.put("told", true); }); t.obj_mut("memory").put("news", false); true }); }
