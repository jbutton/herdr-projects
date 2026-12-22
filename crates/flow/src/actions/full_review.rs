//! `review <id> --full`: a person asks for a full review of a task's work, not one of what came after the last review
//! only (finish/review_since.rs). Work that waits for your yes is checked and reviewed now; any other task's next
//! review is a full one.
use super::shared::{say, Said};
use crate::clock::now;
use crate::err::Res;
use crate::flow;
use crate::json::*;
use crate::runner::{runner_alive, spawn_runner};
use crate::store::settings::lookup::work;
use crate::store::tasks::{assert_unarchived, find, update, Change};

pub fn full_review(id: &str) -> Res<Said> {
    let cid = find(id)?.t("id");
    let mut at_once = false;
    let t = update(&cid, |t| {
        assert_unarchived(t)?;
        if !flow::task::is_agent_task(t) || t.s("stage") == "done" { crate::fail!("{cid} has no work to review."); }
        if work(Some(t)).s("review.when") == "never" { crate::fail!("{cid} is not reviewed (review.when never)."); }
        t.put("fullReviewAt", now());
        at_once = t.s("stage") == "approval" && !t.b("mergeIntent") && !runner_alive(t);
        if at_once { t.put("stage", "checking"); t.put("msg", ""); t.put("since", now()); }
        Ok(Change::Write)
    })?;
    if !at_once { return Ok(say(t, format!("{cid}: its next review is a full one"))); }
    flow::sidebar::tell_sidebar(&t);
    spawn_runner("pipeline", &cid, &[]);
    Ok(say(t, format!("{cid}: checked and reviewed again now, in full")))
}
