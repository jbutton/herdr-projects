//! What a task's agent launched in its pane, to end when the task is stopped: the pane's whole process tree below its
//! shell, split into the pane's own (its shell, the agent, the agent's helpers and what they run, procs.rs's rule, and
//! what its program started with itself, with_agent.rs) and what the agent launched (a command in its group that is no
//! helper, one in a group of its own that is not the agent's own, a job of the shell, and everything those run).
use super::cli::kids;
use super::procs::{helpers, own};
use super::with_agent::{shared, started_with};
use super::Herdr;
use crate::json::*;

/// A pane's tree: `own` is kept (the agent stays, for a later reply), `launched` is what the agent started. `agent` is
/// its program, `with` what that started with itself: both are in `own` too.
#[derive(Default)]
pub struct Tree { pub shell: Option<i64>, pub agent: Vec<i64>, pub with: Vec<i64>, pub own: Vec<i64>, pub launched: Vec<i64> }

/// What herdr says of the pane, with the program `agent` at its front: its shell, the processes of its front group, and
/// the pane's own among them (the shell and the agent itself).
struct Front { shell: Option<i64>, front: Vec<i64>, roots: Vec<i64> }
fn front(api: &Herdr, id: &str, agent: &str) -> Option<Front> {
    let i = api.process_info(id)?;
    let procs: Vec<&Value> = i.arr("foreground_processes").iter().filter(|p| crate::gate::is_int(p.at("pid"))).collect();
    let front: Vec<i64> = procs.iter().map(|p| p.i("pid")).collect();
    let shell = crate::gate::is_int(i.at("shell_pid")).then(|| i.i("shell_pid"));
    let lead = i.i("foreground_process_group_id");
    let agent_itself = |p: &&&Value| (Some(lead) != shell && p.i("pid") == lead) || (!agent.is_empty() && p.s("name") == agent);
    let roots = shell.into_iter().chain(procs.iter().filter(agent_itself).map(|p| p.i("pid"))).collect();
    Some(Front { shell, front, roots })
}
/// The pane's tree, with the program `agent` at its front. None: herdr does not say what runs in it.
pub fn tree(api: &Herdr, id: &str, agent: &str) -> Option<Tree> {
    let Front { shell, front, roots } = front(api, id, agent)?;
    let kind = agent;
    let agent: Vec<i64> = roots.iter().copied().filter(|p| Some(*p) != shell && !agent.is_empty()).collect(); // no agent there: a program of yours
    let with = started_with(&agent);
    // roots: the shell and the agent itself, whose other processes are each looked at; helpers keep what they run
    let (mut helpers, rest) = helpers(&front, &roots);
    let mut launched: Vec<i64> = rest.into_iter().map(|(p, _)| p).filter(|p| !with.contains(p)).collect();
    let mut queue: Vec<i64> = shell.into_iter().chain(front.iter().copied()).collect();
    let mut seen = queue.clone();
    while let Some(p) = queue.pop() {
        let Ok(k) = kids(p) else { continue };
        for c in k {
            if seen.contains(&c) { continue; }
            seen.push(c);
            if with.contains(&c) { if !shared(c) { queue.push(c); } continue; } // what the shared one runs may be another agent's
            queue.push(c);
            if launched.contains(&p) { launched.push(c); }
            else if helpers.contains(&p) || own(c, &front, kind, agent.contains(&p)) { helpers.push(c); } // a helper in a group of its own
            else { launched.push(c); }
        }
    }
    let own = roots.into_iter().chain(helpers).chain(with.iter().copied()).collect();
    Some(Tree { shell, agent, with, own, launched })
}
/// The same tree with the agent's helpers not told from the rest: `own` is the shell and the agent itself, `launched`
/// everything below them. `kids`: who runs under whom, as read at once, so nothing is asked process by process.
pub fn tree_whole(api: &Herdr, id: &str, agent: &str, kids: &dyn Fn(i64) -> Vec<i64>) -> Option<Tree> {
    let Front { shell, front, roots } = front(api, id, agent)?;
    let mut launched: Vec<i64> = vec![];
    let mut queue: Vec<i64> = roots.iter().chain(&front).copied().collect();
    while let Some(p) = queue.pop() {
        if !roots.contains(&p) { if launched.contains(&p) { continue; } launched.push(p); }
        queue.extend(kids(p).into_iter().filter(|k| !roots.contains(k) && !launched.contains(k)));
    }
    Some(Tree { shell, own: roots, launched, ..Default::default() })
}
