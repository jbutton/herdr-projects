//! Whose a process is, for `limit.memory`: found as a stop and a clean-up find what a task started (herdr/launched.rs,
//! leftovers/ends.rs), with who runs under whom read in one go. A task's are what runs below its agent and its reviewer
//! in their panes, below the board's own run for it (its setup, its check), and what those left behind: from its
//! folders in none of its panes, or started with its temporary folder, and the one that started it has ended (what you
//! started there yourself, in an editor or another terminal, still runs under that). Never the agent's or the reviewer's own program,
//! a shell of a pane, or the board's own runs. Where herdr does not say what runs in the panes, what was left behind
//! cannot be told from yours, and is nobody's.
use crate::flow::task::h;
use crate::herdr::launched::{tree_whole, Tree};
use crate::json::*;
use crate::leftovers::ends::{folders, sort_by};
use crate::leftovers::procs::{family::{left_behind, Family, Proc}, own_line, this_program};
use crate::store::files::marker_alive;

/// Who started it: the agent, the reviewer, the repo's setup or check, or one of them (`Left`: its parent has ended).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role { Agent, Reviewer, Setup, Check, Left }
impl Role { pub fn name(self) -> &'static str { match self { Role::Agent => "agent", Role::Reviewer => "reviewer", Role::Setup => "setup", Role::Check => "check", Role::Left => "left" } } }

/// A task's processes now. `sure`: herdr said what runs in every pane, so one that is not here is not the task's.
pub struct Whose { family: Family, line: Vec<i32>, own: Vec<(i32, Role)>, started: Vec<(i32, Role)>, pub sure: bool }
impl Whose {
    pub fn of(t: &Obj) -> Whose {
        let (api, family, line) = (h(t), Family::now(), own_line());
        let mut w = Whose { family, line, own: vec![], started: vec![], sure: true };
        let link = t.at("link");
        // Below the board's own runs is nobody's here: a task it starts from there is not this one.
        let kids = |f: &Family, p: i64| f.kids(p as i32).into_iter().map(|k| k.pid).filter(|k| !boards_own(&w.line, *k)).map(i64::from).collect::<Vec<i64>>();
        let runner = t.at("runner");
        if marker_alive(runner) && this_program(runner.i("pid") as i32) {
            let role = if t.s("stage") == "setup" { Role::Setup } else { Role::Check };
            let below = w.family.below(runner.i("pid") as i32, &|p| boards_own(&w.line, p));
            w.started.extend(below.iter().map(|p| (p.pid, role)));
        }
        let mut agent = String::new();
        let (mut own, mut started) = (vec![], vec![]);
        for (pane, role) in [(link.s("pane"), Role::Agent), (link.at("reviewer").s("pane"), Role::Reviewer)] {
            if pane.is_empty() { continue; }
            // No agent there: what runs in the pane may be yours.
            let a = match api.agent_get(pane) { Ok(Some(a)) => a, Ok(None) => continue, Err(_) => { w.sure = false; continue } };
            if role == Role::Agent { agent = a.t("agent"); }
            let Some(Tree { shell, own: its_own, launched, .. }) = tree_whole(&api, pane, a.s("agent"), &|p| kids(&w.family, p)) else { w.sure = false; continue };
            own.extend(its_own.into_iter().filter(|p| Some(*p) != shell).map(|p| (p as i32, role)));
            started.extend(launched.into_iter().map(|p| (p as i32, role)));
        }
        let left = sort_by(t, &api, &folders(t), &|p| tree_whole(&api, p, &agent, &|p| kids(&w.family, p)));
        if left.unsaid.is_some() { w.sure = false; }
        else {
            let found: Vec<i32> = left.loose.iter().copied().chain(left.elsewhere_pids(t, &left.loose)).collect();
            started.extend(found.iter().filter(|p| left_behind(**p, &found)).map(|p| (*p, Role::Left)));
        }
        w.own = own;
        w.started.extend(started);
        w
    }
    /// Whose the process is, and whether it is that one's own program (true) or one it started. None: not the task's.
    pub fn role(&self, pid: i32) -> Option<(Role, bool)> {
        if boards_own(&self.line, pid) { return None; }
        let of = |v: &[(i32, Role)]| v.iter().find(|(p, _)| *p == pid).map(|(_, r)| *r);
        of(&self.own).map(|r| (r, true)).or_else(|| of(&self.started).map(|r| (r, false)))
    }
    /// A process and everything it started, itself first; never an agent's own program or the board's.
    pub fn group(&self, p: &Proc) -> Vec<Proc> {
        let below = self.family.below(p.pid, &|k| boards_own(&self.line, k) || self.own.iter().any(|(o, _)| *o == k));
        std::iter::once(p.clone()).chain(below).collect()
    }
}
/// The board's own: this process, the ones it runs under, and every run of its program.
fn boards_own(line: &[i32], pid: i32) -> bool { line.contains(&pid) || this_program(pid) }
