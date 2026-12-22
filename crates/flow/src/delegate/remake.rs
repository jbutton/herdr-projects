//! A worktree that archiving removed (`archive.cleanup`, land/cleanup_archived.rs), made again from the task's branch at
//! the same place, so that its agent finds its conversation: when an agent starts on the restored task, or a step of
//! the finish line runs. The repo's setup, which prepares a fresh worktree before its agent starts, is here too.
use super::worktree::copy_includes;
use crate::err::Res;
use crate::json::*;
use crate::plan::{lock::lock, untouched::ignored_mark};
use crate::runner::{sh, Guard};
use crate::store::failures::failure_patch;
use crate::store::repos::{cwd_of, folder_of, git_out, git_slow};
use crate::store::settings::lookup::setting;
use crate::store::settings::values::{command_of, list_of};
use crate::store::tasks::Task;
use std::path::Path;

/// On the task: when archiving removed its worktree.
pub const REMOVED: &str = "treeRemoved";

pub fn has_branch(t: &Obj) -> bool { t.b("branch") && git_out(&folder_of(t.s("id")), &["rev-parse", "--verify", "-q", &format!("refs/heads/{}", t.s("branch"))]).is_ok() }
/// Archiving removed its worktree and its branch is gone too: nothing to make it from, the next start is a new round.
pub fn nothing_left(t: &Obj) -> bool { t.b(REMOVED) && !(t.b("worktree") && Path::new(t.s("worktree")).exists()) && !has_branch(t) }
/// What a restored task says then.
pub fn gone_words(t: &Obj) -> String { format!("Its branch {} is gone: an agent started on it begins afresh.", t.s("branch")) }

/// Made again and set up, before anything reads it or an agent starts in it. None: its setup failed, or was called off.
/// A plan that waits for its yes compares the worktree with what stood there when it was asked for (plan/untouched.rs):
/// that is this new worktree now, what git ignores in it as its setup left it, and read-only again as it was.
pub fn ready(id: &str, g: &mut Guard, t: Task) -> Res<Option<Task>> {
    if !t.b(REMOVED) { return Ok(Some(t)); }
    let (marked, locked) = (t.at("plan").at("ignored").is_object(), t.at("plan").b("locked"));
    let t = remake(g, t)?;
    let Some(t) = set_up(id, g, t)? else { return Ok(None) };
    if !marked && !locked { return Ok(Some(t)); }
    let ignored = if marked { ignored_mark(&cwd_of(&t), None) } else { None };
    let locked = locked && lock(&t);
    Ok(Some(g.set(|t| { let p = t.obj_mut("plan"); p.put("locked", locked); if let Some(i) = ignored { p.put("ignored", i); } })?))
}
pub fn remake(g: &mut Guard, t: Task) -> Res<Task> {
    if !t.b(REMOVED) { return Ok(t); }
    if nothing_left(&t) { crate::fail!("Its worktree was removed when it was archived, and its branch {} is gone. Delegate it again: an agent begins afresh.", t.s("branch")); }
    let (root, wt) = (folder_of(t.s("id")), t.t("worktree"));
    if !Path::new(&wt).exists() {
        let _ = git_out(&root, &["worktree", "prune"]);
        git_slow(&root, &["worktree", "add", &wt, t.s("branch")], 600000)?;
        copy_includes(&root, Path::new(&wt), &list_of(&setting("workspace.include", Some(&t))));
    }
    // Set up again before its agent starts, or before its check where none does.
    g.set(|t| { t.del(REMOVED); t.put("fresh", true); t.put("setupPending", true);
        // What a plan knew of the old one's ignored files, and its lock, went with it.
        if t.at("plan").is_object() { let p = t.obj_mut("plan"); p.del("ignored"); p.put("locked", false); }
    })
}
/// The repo prepares a fresh worktree itself: setup runs as a plain subprocess, before the agent starts. None: it
/// failed, and the task says so, or the start was called off.
pub fn set_up(id: &str, g: &mut Guard, mut t: Task) -> Res<Option<Task>> {
    if !t.b("fresh") { return Ok(Some(t)); }
    t = g.set(|t| t.put("fresh", false))?;
    let setup = command_of(&setting("workspace.setup", Some(&t)));
    if !setup.is_empty() {
        t = g.set(|t| { t.put("stage", "setup"); t.put("msg", format!("Setting up: {setup}")); })?;
        let env = vec![("HERDR_PROJECTS_ID".to_string(), t.t("id")), ("HERDR_PROJECTS_WORKTREE".into(), cwd_of(&t).display().to_string()), ("HERDR_PROJECTS_REPO".into(), folder_of(id).display().to_string())];
        let alive = || g.check().is_ok();
        let out = sh(&setup, &cwd_of(&t), &env, 15.0, Some(&alive), None);
        if out.aborted { return Ok(None); }
        if !out.ok {
            let said = crate::limits::memory::tell::with_ended(id, &out.out);
            let cwd = cwd_of(&t).display().to_string();
            g.set(|t| {
                t.put("stage", "failed"); t.put("setupPending", true); t.put("msg", "Setup failed");
                for (k, v) in failure_patch(&obj(json!({ "stage": "setup", "title": "Setup failed", "detail": format!("Command: {setup}\nFolder: {cwd}\n\n{}", if said.is_empty() { "No output" } else { &said }), "next": "Fix the setup problem in the working folder, then finish again. The setup is retried before the check." }))) { t.insert(k, v); }
            })?;
            return Ok(None);
        }
    }
    if t.b("setupPending") { t = g.set(|t| t.put("setupPending", false))?; }
    Ok(Some(t))
}
