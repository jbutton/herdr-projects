//! With `merge.checks required`: every run of a required check on the commit counts, as GitHub holds a merge until each
//! is through. A workflow that runs for the push and for the pull request makes two checks of one name, and the newest
//! run alone (readable.rs) says nothing of the other event's: an older run still going is waited for, and one that
//! failed counts unless a newer run for the same event replaced it. A run that is still to come, or has not listed the
//! required job yet, is waited for too. Used by counted.rs and checks.rs.
use super::expected::{disabled, flows_by_event, waited_past, MAYBE_MS};
use super::readable::{event_of, outruns, refused, run_of, runs, Read};
use super::{checks::{name, unique, word}, triggers::Runs};
use crate::flow::git::{CHECK_BAD, CHECK_GOOD};
use crate::json::*;
use std::path::Path;

fn required(c: &Value, only: &[String]) -> bool { !c.b("run") && only.contains(&name(c)) }
/// The required checks of older runs that a newer one does not answer for. Which event a run was for is asked only
/// where one failed: where GitHub does not answer, it is still waited for; where the token may not ask, the check is
/// left to GitHub, which refuses the merge if it counts.
pub fn older(root: &Path, read: &Read, only: &[String]) -> Vec<Value> {
    let mut asked = None;
    read.outrun.iter().filter(|c| required(c, only)).filter_map(|c| {
        let w = word(c);
        if CHECK_GOOD.contains(&w.as_str()) { return None; }
        if !CHECK_BAD.contains(&w.as_str()) { return Some(c.clone()); }
        match asked.get_or_insert_with(|| runs(root, read.view.s("headRefOid"))) {
            Ok(all) => {
                let event = event_of(c, all);
                let replaced = event.is_some() && read.listed().iter().chain(&read.outrun).any(|o| outruns(o, c) && event_of(o, all) == event);
                (!replaced).then(|| c.clone())
            }
            Err(r) if refused(r) => None,
            Err(_) => { let mut c = c.clone(); c["status"] = json!("IN_PROGRESS"); c["conclusion"] = json!(""); Some(c) }
        }
    }).collect()
}
/// The required checks listed for one run of their workflow while another is still to list them: a run on the commit
/// not through yet without the job, or none yet for the push or the pull request where the workflow in the branch runs
/// for it. A push's run is waited for only `MAYBE_MS`, as one that may not run is: GitHub starts it within seconds, or
/// never (a branch pushed with a workflow's own token).
pub fn to_come(t: &Obj, root: &Path, base: &str, head: &str, read: &Read, only: &[String]) -> Vec<String> {
    let listed: Vec<(u64, String)> = read.listed().iter().chain(&read.outrun).filter(|c| required(c, only)).filter_map(|c| Some((run_of(c)?, name(c)))).collect();
    if listed.is_empty() { return vec![]; }
    let all = match runs(root, head) {
        Ok(all) => all,
        Err(r) if refused(&r) => return vec![],
        Err(_) => return unique(listed.into_iter().map(|(_, n)| n)),
    };
    let flows = flows_by_event(t, base);
    let given_up = waited_past(t, head, MAYBE_MS);
    let mut off: Option<Vec<String>> = None;
    let mut out = vec![];
    for (run, n) in &listed {
        let Some(file) = all.iter().find(|r| r.number() == Some(*run)).map(|r| r.file()) else { continue };
        let of_file: Vec<_> = all.iter().filter(|r| r.file() == file).collect();
        let lists = |r: Option<u64>| listed.iter().any(|(q, m)| Some(*q) == r && m == n);
        let unlisted = of_file.iter().any(|r| !r.status.eq_ignore_ascii_case("completed") && !lists(r.number()));
        // Where GitHub names no events, no run is known to be missing.
        let missing = of_file.iter().all(|r| !r.event.is_empty()) && flows.iter().filter(|(f, ..)| f == file).flat_map(|(_, _, on)| on).any(|(event, how)| {
            let sure = event == "pull_request" && *how == Runs::Always;
            ["push", "pull_request"].contains(&event.as_str()) && *how != Runs::Never && (sure || !given_up) && !of_file.iter().any(|r| r.event == *event)
        });
        if unlisted || (missing && !off.get_or_insert_with(|| disabled(root)).iter().any(|f| f == file)) { out.push(n.clone()); }
    }
    unique(out)
}
/// GitHub's words for a merge it refuses while a required check is not through: `Required status check "x" is in
/// progress`, `2 of 3 required status checks are expected`. The check it names, or all the required ones.
pub fn said_running(said: &str, only: &[String]) -> Option<Vec<String>> {
    if !crate::re!(r"(?i)required status checks?\b[^\n]*\b(in progress|expected|pending|queued|waiting)\b").is_match(said) { return None; }
    let named: Vec<String> = crate::re!(r#"(?i)required status check "([^"\n]+)""#).captures_iter(said).map(|c| c[1].to_string()).collect();
    Some(if named.is_empty() { only.to_vec() } else { unique(named) })
}
