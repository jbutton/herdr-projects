//! An agent's own helpers (what its program started with itself: herdr/with_agent.rs), ended once the agent is gone:
//! those under it in its terminal, and those from the task's folders that left it, told by when they began. Each is
//! remembered with the moment it began, so an id that means another process by then is not touched. Codex's app server
//! serves every Codex: it is ended only when no other Codex runs, and is never named for you to end.
use super::ends::Sorted;
use super::procs::{end_seen, family::{left_behind, seen, still, Proc}, line_of, programs};
use crate::herdr::with_agent::{began, serves_one, shared, WITHIN_MS};
use crate::json::*;

/// Before its first prompt an agent has been asked for nothing: what began in the time its program took to be ready
/// (`startedAgentAt` is when it was) is its own. A start takes no longer than this, or its helpers are only named.
const READY_MS: i64 = 30_000;

/// The agent's program, and its helpers.
#[derive(Default)]
pub struct Helpers { agent: Vec<Proc>, its: Vec<Proc> }
impl Helpers {
    /// Those in the agent's terminal and among `found` (from the task's folders, in none of its panes), and the rest
    /// of `found`.
    pub fn of(t: &Obj, s: &Sorted, found: Vec<i32>) -> (Helpers, Vec<i32>) {
        let (agent, with) = s.tree.as_ref().map(|tr| (tr.agent.clone(), tr.with.clone())).unwrap_or_default();
        let time = match (agent.iter().filter_map(|p| began(*p)).min(), t.i("startedAgentAt")) {
            (Some(a), _) => Some(a..=a + WITHIN_MS),
            (None, at) if agent.is_empty() && at > 0 => Some(at - READY_MS..=at),
            _ => None,
        };
        // One you started there yourself still runs under your terminal or editor.
        let its_own = |p: i32| shared(p as i64) || (time.as_ref().zip(began(p as i64)).is_some_and(|(r, b)| r.contains(&b)) && {
            let above: Vec<i32> = line_of(p).into_iter().filter(|a| found.contains(a) || shared(*a as i64)).collect();
            left_behind(p, &above)
        });
        let (mine, rest): (Vec<i32>, Vec<i32>) = found.iter().copied().partition(|p| its_own(*p));
        let procs = |v: Vec<i32>| v.into_iter().filter_map(seen).collect::<Vec<Proc>>();
        (Helpers { agent: procs(agent.iter().map(|p| *p as i32).collect()), its: procs(with.iter().map(|p| *p as i32).chain(mine).collect()) }, rest)
    }
    /// End them, once the agent is gone (its terminal closed a moment ago); while it is there they stay with it. What
    /// would not end, in words.
    pub fn end(mut self) -> Vec<String> {
        self.its.retain(still);
        if self.its.is_empty() { return vec![]; }
        for _ in 0..10 { if !self.agent.iter().any(still) { break; } std::thread::sleep(std::time::Duration::from_millis(100)); }
        if self.agent.iter().any(still) { return vec![]; }
        let another = || programs("codex").into_iter().map(i64::from).any(|p| !shared(p) && !serves_one(p));
        if self.its.iter().any(|p| shared(p.pid as i64)) && another() { self.its.retain(|p| !shared(p.pid as i64)); }
        end_seen(&self.its).into_iter().map(|p| format!("{}, which would not end", crate::herdr::busy::found(p as i64))).collect()
    }
}
