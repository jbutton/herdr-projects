//! `approve --anyway` past GitHub's checks that failed, or that did not finish within `check.timeout`: the yes is for the
//! commit and the failed checks the human was shown (`checksShown`), kept with the approval (`mergeIntent.anyway`).
//! Another commit (main merged in), or a check or workflow that failed since, is not what they said yes to: the checks
//! are looked at as ever, and one that failed waits for them again.
use super::checks::{failed_on, name, unique, Look};
use crate::json::*;

/// What the human is shown when a merge stops at GitHub's checks: on this commit, these failed, or some did not finish.
pub fn shown(head: &str, failed: &[String], late: bool) -> Value { json!({ "head": head, "checks": failed, "late": late }) }
/// What they were shown of the commit they approve now. A pull request's watch may take `prFailure` off meanwhile.
fn seen(t: &Obj) -> Option<&Value> { let s = t.at("checksShown"); (s.b("head") && s.at("head") == t.at("reviewedHead")).then_some(s) }
pub fn was_shown(t: &Obj) -> bool { seen(t).is_some() }
/// The same in words, for the question a yes answers. None: they were shown nothing that stands for this commit.
pub fn words(t: &Obj) -> Option<String> {
    let s = seen(t)?;
    let names = strings(s.at("checks"));
    Some(if names.is_empty() { "GitHub's checks did not finish".into() } else { format!("GitHub's checks failed on its pull request: {}", names.join(", ")) })
}
/// The yes, for all of that. `all`: checks failed that GitHub gave no names for. None: there is nothing to go past.
pub fn given(t: &Obj) -> Option<Value> {
    let recorded = failed_on(t).map(|_| strings(t.at("prFailure").at("checks")));
    if recorded.is_none() && !was_shown(t) { return None; }
    let all = recorded.as_ref().is_some_and(|n| n.is_empty());
    let names = unique(recorded.unwrap_or_default().into_iter().chain(seen(t).map(|s| strings(s.at("checks"))).unwrap_or_default()));
    Some(json!({ "head": t.at("reviewedHead"), "checks": names, "all": all }))
}
fn said(t: &Obj) -> &Value { t.at("mergeIntent").at("anyway") }
/// Was this merge approved past checks that failed or did not finish, whatever they were?
pub fn was_given(t: &Obj) -> bool { said(t).is_object() }
/// Is the yes for the commit that would merge?
pub fn this_commit(t: &Obj) -> bool { let at = said(t).s("head"); !at.is_empty() && at == t.at("mergeIntent").s("verifiedHead") }
/// What the checks come to under that yes. `flows`: the workflows whose run failed, which GitHub may list no job of; one
/// with a failed job among the checks is that job's failure. All that failed was said yes to: it passes, and what still
/// runs is not waited for. Else all of it failed, and is shown.
pub fn judged(t: &Obj, look: Look, flows: Vec<Value>) -> Look {
    let mut failed = match look { Look::Failed(l) => l, _ => vec![] };
    for f in flows { if !failed.iter().any(|c| name(c) == name(&f) || c.s("workflowName") == name(&f)) { failed.push(f); } }
    let known = strings(said(t).at("checks"));
    if said(t).b("all") || failed.iter().all(|c| known.contains(&name(c))) { Look::Passed } else { Look::Failed(failed) }
}
