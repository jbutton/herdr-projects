//! What a later review reads: only what came after the commit the last finished review looked at, with the findings
//! that review left, whether or not somebody replied in between (docs/gate.md). None: a full review of the branch.
use crate::gate;
use crate::json::*;
use crate::store::repos::git_out;
use crate::store::reviews::{full_asked, review_history};
use std::path::Path;

/// The findings of the last finished review, and the change as the reviewer gets it: with `since`, the commit that
/// review looked at, and in `range` the git command that shows what is new. None: the first review, a description that
/// changed since, a person who asked for a full one, a branch that no longer holds that commit, or that commit on main
/// already (the branch's own change is then only what is new).
/// Work with nothing to land has no commit to go by: there, only a round the review sent back is a later one.
pub fn since(t: &Obj, change: Option<&Value>, to_land: bool) -> Option<(Vec<Value>, Option<Value>)> {
    let last = review_history(t).into_iter().rfind(gate::is_tagged)?;
    if t.i("describedAt") > last.i("began") || full_asked(t) { return None; }
    let earlier = last.arr("findings").to_vec();
    if !to_land { return (t.i("reviewRounds") > 0).then_some((earlier, change.cloned())); }
    let mut new = change?.clone();
    let (from, head, dir) = (last.s("head"), new.t("head"), Path::new(t.s("worktree")));
    let start = new.s("range").split("...").next().unwrap_or("").to_string();
    let holds = |tip: &str| git_out(dir, &["merge-base", "--is-ancestor", from, tip]).is_ok();
    if from.is_empty() || !holds(&head) || holds(&start) { return None; }
    let range = format!("{from}..{head}");
    // With a merge in between, commit by commit without main's own: of a merge git shows how its conflicts were settled.
    let merged = git_out(dir, &["rev-list", "--merges", "-n1", &range]).map(|m| !m.is_empty()).unwrap_or(true);
    let main = Some(t.s("syncedTo")).filter(|s| !s.is_empty()).map(|s| format!(" ^{s}")).unwrap_or_default();
    let stat = if merged { String::new() } else { git_out(dir, &["diff", "--shortstat", &range]).unwrap_or_default() };
    new["range"] = json!(if merged { format!("git log -p --reverse --remerge-diff {range}{main}") } else { format!("git diff {range}") });
    new["stat"] = json!(stat);
    new["since"] = json!(from);
    Some((earlier, Some(new)))
}
