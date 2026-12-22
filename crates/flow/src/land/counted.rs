//! Which of the pull request's checks count for the merge: all of them, or with `merge.checks required` only those that
//! the branch it merges into requires, every run of them (every_run.rs). Used by checks.rs, merge.rs and the pull requests' watch (housekeeping/prs.rs).
use super::{checks, every_run, expected, readable};
use crate::flow::git::{CHECK_BAD, CHECK_GOOD};
use crate::json::*;
use crate::store::settings::lookup::setting_text;
use std::path::Path;

/// The checks that count. `only`: the names of the required ones where only they do; empty where every check counts:
/// with `github`, where nothing is required, and where GitHub cannot say.
pub struct Counted { pub checks: Vec<Value>, pub only: Vec<String> }
impl Counted {
    /// The required checks that none listed is.
    pub fn not_listed(&self) -> Vec<String> { self.only.iter().filter(|n| !self.checks.iter().any(|c| is(c, n))).cloned().collect() }
    /// Those seen on this commit before and gone from the list (checks::missing) that still count.
    pub fn gone(&self, t: &Obj, head: &str, via: &str) -> Vec<String> {
        checks::missing(t, head, via, &self.checks).into_iter().filter(|n| self.only.is_empty() || self.only.contains(n)).collect()
    }
}
/// A check of this name: a workflow's run read as itself (readable.rs) is not the check a branch requires, its job is.
fn is(c: &Value, name: &str) -> bool { !c.b("run") && checks::name(c) == name }
/// `read`: the pull request with its checks and, where asked for, its `baseRefName`.
pub fn counted(t: &Obj, root: &Path, read: &readable::Read) -> Counted {
    let (v, listed) = (&read.view, read.listed());
    let all = || Counted { checks: listed.to_vec(), only: vec![] };
    if setting_text("merge.checks", Some(t)) != "required" || ["MERGED", "CLOSED"].contains(&v.s("state")) { return all(); }
    let base = if v.b("baseRefName") { v.t("baseRefName") } else { crate::sync::main_branch(root, t) };
    let (only, true) = expected::required_said(root, &base) else { return all() };
    if only.is_empty() { return all(); }
    // Read without the Checks permission, a required one not found may be a job still to come, or one this token never
    // sees: what still runs is waited for until that is known. One that failed is not.
    let unsure = !read.unread.is_empty() && only.iter().any(|n| !listed.iter().any(|c| is(c, n)));
    let runs = |c: &Value| { let w = checks::word(c); !CHECK_GOOD.contains(&w.as_str()) && !CHECK_BAD.contains(&w.as_str()) };
    let mut checks: Vec<Value> = listed.iter().filter(|c| only.iter().any(|n| is(c, n)) || (unsure && runs(c))).cloned().collect();
    checks.extend(every_run::older(root, read, &only));
    Counted { checks, only }
}
