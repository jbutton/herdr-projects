//! What an agent's own program starts with itself, within a few seconds of its own start (Codex's runtime helpers, its
//! MCP servers): the agent's own, whatever its streams and group, kept while the agent is there and ended once it is
//! gone (leftovers/helpers.rs in sw-flow). A program started later is a command of the agent's, or yours. And Codex's
//! app server, which is no one agent's: the first Codex starts it, and every Codex of yours then works through it, so
//! what runs under it may be another agent's and is never looked at from here.
use super::cli::{fake, kids};
use super::procs::command;

/// How long after its agent's program a program of its own may start. Codex's come about four seconds after it.
pub const WITHIN_MS: i64 = 8000;

/// When a process began, in milliseconds since 1970, where the system tells (this user's own processes).
pub fn began(pid: i64) -> Option<i64> {
    if let Some(f) = fake().filter(|f| f.stands_for(pid)) { return f.born(pid).parse().ok(); }
    real(pid)
}
#[cfg(target_os = "macos")]
fn real(pid: i64) -> Option<i64> {
    let mut i: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let n = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    (unsafe { libc::proc_pidinfo(pid as i32, libc::PROC_PIDTBSDINFO, 0, &mut i as *mut _ as *mut libc::c_void, n) } == n).then(|| i.pbi_start_tvsec as i64 * 1000 + i.pbi_start_tvusec as i64 / 1000)
}
#[cfg(not(target_os = "macos"))]
fn real(pid: i64) -> Option<i64> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let ticks: i64 = s[s.rfind(')')? + 2..].split(' ').nth(19)?.parse().ok()?;
    let boot: i64 = std::fs::read_to_string("/proc/stat").ok()?.lines().find_map(|l| l.strip_prefix("btime "))?.trim().parse().ok()?;
    Some(boot * 1000 + ticks * 1000 / unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as i64)
}
/// Is it Codex's app server that all of them share, or the program that keeps that one up to date?
pub fn shared(pid: i64) -> bool { command(pid).is_some_and(|c| shared_line(&c)) }
/// Is it a server of its own for one program (an editor, an app), which does not work through the shared one?
pub fn serves_one(pid: i64) -> bool { command(pid).is_some_and(|c| c.contains(" exec-server ") || (c.contains(" app-server ") && !shared_line(&c))) }
fn shared_line(c: &str) -> bool {
    let Some((program, rest)) = c.split_once(" app-server ") else { return false };
    program.ends_with("codex") && (rest.contains("--managed-daemon") || rest.contains("daemon pid-update-loop"))
}
/// What the agent's program (`agent`: it, and its wrapper if it has one) started with itself, and what those started
/// in the same few seconds. The shared app server is among them whenever it began, with nothing of what it runs.
pub fn started_with(agent: &[i64]) -> Vec<i64> {
    let from = agent.iter().filter_map(|p| began(*p)).min();
    let in_time = |p: i64| from.zip(began(p)).is_some_and(|(a, b)| (a..=a + WITHIN_MS).contains(&b));
    let (mut out, mut todo) = (vec![], agent.to_vec());
    while let Some(p) = todo.pop() {
        for c in kids(p).unwrap_or_default() {
            if agent.contains(&c) || out.contains(&c) { continue; }
            if shared(c) { out.push(c); } else if in_time(c) { out.push(c); todo.push(c); }
        }
    }
    out
}
