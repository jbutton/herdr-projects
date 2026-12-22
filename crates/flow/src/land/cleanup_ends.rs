//! What a clean-up ends right before a task's worktree goes, by a stop's rules (leftovers/ends.rs): what its agent
//! launched in its terminal, and what runs from its worktree and temporary folder in none of its panes (a dev server
//! handed to init). Never what runs in its other panes (yours, its reviewer's): that is named for you to end, with what
//! would not end and what was started for it and runs elsewhere. Archive ends nothing but the agent's own helpers, once
//! the agent is gone (leftovers/helpers.rs), as a clean-up does: it names what still runs from the worktree, which that
//! keeps, also under `archive.cleanup` (cleanup_archived.rs).
use crate::herdr::Herdr;
use crate::json::*;
use crate::leftovers::helpers::Helpers;
use crate::leftovers::ends::{end_started, folders, found_where, sort, worktree, Ended, Sorted};
use crate::leftovers::procs::in_folder;

/// The program herdr sees in the task's pane, if any.
fn agent_of(api: &Herdr, t: &Obj) -> Option<String> { t.at("link").so("pane").and_then(|p| api.agent_get(p).ok().flatten()).map(|a| a.t("agent")) }

/// End what the task left running from its folders, before its worktree goes: what was ended, and what still runs.
pub fn before_removal(t: &Obj) -> Ended {
    let api = crate::flow::task::h(t);
    let (mut out, s, _) = end_started(t, &api, agent_of(&api, t).as_deref());
    out.left.extend(s.theirs.iter().map(|p| format!("{}, from another of its panes", found_where(*p))));
    out
}

/// The agent's own helpers, looked for while its panes are still there: to end once it is gone.
pub fn helpers(t: &Obj) -> Helpers { before_archive(t).map(|(_, h)| h).unwrap_or_default() }
/// What runs from the worktree an archive keeps, sorted while its panes are still there, and its agent's own helpers.
/// None: the task has neither a pane nor a folder left.
pub fn before_archive(t: &Obj) -> Option<(Sorted, Helpers)> {
    let dirs = folders(t);
    if dirs.is_empty() && !t.at("link").b("pane") { return None; }
    let api = crate::flow::task::h(t);
    let mut s = sort(t, &api, agent_of(&api, t).as_deref().unwrap_or(""), &dirs);
    if s.unsaid.is_some() { return Some((s, Helpers::default())); }
    let found = s.loose.iter().copied().chain(s.elsewhere_pids(t, &s.loose)).collect();
    let (h, rest) = Helpers::of(t, &s, found);
    s.loose.retain(|p| rest.contains(p));
    Some((s, h))
}
/// What still runs from it, in words, once its space is `closed` (or not): what ran in none of its panes, and what ran
/// in them beside their shells and its agent if it outlives its space by a moment. Nothing where herdr did not say.
/// Its agent's own helpers are ended first, unless the agent is still there.
pub fn still_running(t: &Obj, before: Option<(Sorted, Helpers)>, closed: bool) -> Vec<String> {
    let Some((s, helpers)) = before else { return vec![] };
    if s.unsaid.is_some() { return vec![]; }
    let stays = if closed || s.tree.as_ref().is_some_and(|tr| tr.agent.is_empty()) { helpers.end() } else { vec![] };
    let Some(wt) = worktree(t) else { return stays };
    let mut watch = s.loose.clone();
    if closed {
        let went: Vec<i32> = s.tree.iter().flat_map(|tr| tr.launched.iter().map(|p| *p as i32)).chain(s.theirs.iter().copied()).collect();
        for _ in 0..10 { if !went.iter().any(|p| crate::herdr::procs::running(*p as i64)) { break; } std::thread::sleep(std::time::Duration::from_millis(100)); }
        watch.extend(went);
    }
    let now = in_folder(&wt);
    watch.into_iter().filter(|p| now.contains(p)).map(found_where).chain(stays).collect()
}
