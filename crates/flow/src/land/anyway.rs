//! `approve --anyway` past GitHub's checks that failed, or that did not finish within `check.timeout`: the yes is for the
//! commit and the failed checks the human was shown, kept with the approval (`mergeIntent.anyway`). Another commit (main merged in), or another check that failed since,
//! is not what they said yes to: the checks are looked at as ever, and one that failed waits for them again.
use super::checks::{name, sort, Look};
use crate::json::*;

/// The yes for the failed checks recorded on the task (`prFailure`), on the commit it approves.
pub fn given(t: &Obj) -> Value { json!({ "head": t.at("reviewedHead"), "checks": t.at("prFailure").at("checks") }) }
/// The yes for checks that did not finish on the commit it approves (`checksLate`, checks.rs): not for one that failed.
pub fn given_late(t: &Obj) -> Option<Value> { (t.b("checksLate") && t.at("checksLate") == t.at("reviewedHead")).then(|| json!({ "head": t.at("reviewedHead"), "late": true })) }
fn said(t: &Obj) -> &Value { t.at("mergeIntent").at("anyway") }
/// Was this merge approved past checks that failed or did not finish, whatever they were?
pub fn was_given(t: &Obj) -> bool { said(t).is_object() }
/// Is the yes for the commit that would merge?
pub fn this_commit(t: &Obj) -> bool { let at = said(t).s("head"); !at.is_empty() && at == t.at("mergeIntent").s("verifiedHead") }
/// Is every check that failed among those the yes was for? None were named (GitHub gave no names): it is for all.
pub fn these(t: &Obj, listed: &[Value]) -> bool {
    let known = strings(said(t).at("checks"));
    let Look::Failed(failed) = sort(listed) else { return true };
    (known.is_empty() && !said(t).b("late")) || failed.iter().all(|c| known.contains(&name(c)))
}
