//! Where a branch that is gone at origin was merged: first a task of this board whose branch it was, then the merged
//! pull requests GitHub has of it. Only one that holds the commit the task took from the branch counts, so an older
//! branch of the same name never does.
use super::holds;
use crate::flow::git::{gh, pr_number};
use crate::json::*;
use crate::store::fetch::quiet_git;
use crate::store::repos::{folder_of, git_out};
use crate::store::tasks::{list, ListOpts};
use std::path::Path;

/// `into`: the branch it was merged into; `head`: its last commit; `commit`: what the merge made on `into`; `pr`: its
/// pull request ("#5").
#[derive(Clone, Debug, Default)]
pub struct Landed { pub into: String, pub head: String, pub commit: String, pub pr: String }

/// The branch's last commit as this repo has it, else the one the task took.
pub fn last_copy(tree: &Path, b: &str, known: &str) -> String {
    git_out(tree, &["rev-parse", "--verify", "-q", &format!("refs/remotes/origin/{b}^{{commit}}")]).ok().filter(|c| holds(tree, known, c)).unwrap_or_else(|| known.to_string())
}
/// `known`: a commit the branch had. Err: why it is not known where the branch went, for the question to you.
pub fn landed(root: &Path, t: &Obj, tree: &Path, b: &str, known: &str) -> Result<Landed, String> {
    on_board(root, t, tree, b, known).map_or_else(|| on_github(root, tree, b, known), Ok)
}
fn on_board(root: &Path, t: &Obj, tree: &Path, b: &str, known: &str) -> Option<Landed> {
    list(ListOpts { include_archived: true, ..Default::default() }).into_iter()
        .filter(|x| x.s("id") != t.s("id") && x.s("branch") == b && folder_of(x.s("id")) == root)
        .filter(|x| x.b("prMerged") || (x.b("mergedAt") && super::super::pushed_to(root, x).is_some()))
        .find_map(|x| {
            let head = [x.s("prHead"), x.s("reviewedHead")].into_iter().find(|h| had(tree, h, known, ""))?.to_string();
            Some(Landed { into: super::super::main_branch(root, &x), head, commit: x.t("mergeCommit"), pr: if x.b("pr") { format!("#{}", pr_number(x.s("pr"))) } else { String::new() } })
        })
}
fn on_github(root: &Path, tree: &Path, b: &str, known: &str) -> Result<Landed, String> {
    let r = gh(&["pr", "list", "--head", b, "--state", "merged", "--limit", "20", "--json", "number,state,baseRefName,headRefOid,mergeCommit,isCrossRepository"], root, 60000);
    let all = if r.status == 0 { serde_json::from_str::<Value>(r.stdout.trim()).ok().and_then(|v| v.as_array().cloned()) } else { None };
    let Some(all) = all else {
        let said = [r.stderr.trim(), r.stdout.trim()].join("\n").trim().lines().next().unwrap_or("no answer").trim_end_matches([':', '.']).to_string();
        return Err(format!("GitHub could not say whether it was merged ({said})"));
    };
    // A fork's branch of the same name is another branch.
    all.iter().filter(|p| p.s("state") == "MERGED" && p.b("baseRefName") && !p.b("isCrossRepository")).find(|p| had(tree, p.s("headRefOid"), known, &p.t("number")))
        .map(|p| Landed { into: p.t("baseRefName"), head: p.t("headRefOid"), commit: p.at("mergeCommit").t("oid"), pr: format!("#{}", p.t("number")) })
        .ok_or_else(|| "no merged pull request of it was found".into())
}
/// Whether `head` holds `known`. A head never fetched here is asked of its pull request (`number`), which GitHub keeps.
fn had(tree: &Path, head: &str, known: &str, number: &str) -> bool {
    if head.is_empty() || known.is_empty() { return false; }
    let here = || git_out(tree, &["cat-file", "-e", &format!("{head}^{{commit}}")]).is_ok();
    if !here() && !number.is_empty() { let _ = quiet_git(tree, &["fetch", "--no-tags", "origin", &format!("refs/pull/{number}/head")], 60000); }
    here() && holds(tree, known, head)
}
