//! A reviewer that never starts (an empty screen) or stands still before its first work (the same words on it) is ended
//! long before `review.timeout`, started once more, then `reviewer.fallback` reviews. One that is slow but moves, one
//! whose saved turn shows work, and one that shows a dialog are left alone. The clock is the test's own: no test waits.
//! A program silent from its start is played as real herdr shows it (`silent`, tests/common/agents.rs).
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use sw::json::*;
use sw::store::handovers::{handover_line, handovers};
use sw::store::reviews::{review_history, review_round};

const MIN: i64 = 60_000;
const REVIEWER: &str = "agent start sw-proj-1-r "; // the call that starts the first task's
fn pass() -> Value { json!({ "verdict": { "meets": true, "findings": [], "text": "Looks right." } }) }
fn starts(w: &World) -> Vec<String> { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).map(|c| c.split(' ').nth(4).unwrap_or("").to_string()).collect() }
/// What the task said while its reviewer was waited for: (stage, msg), each once in a row.
type Said = Rc<RefCell<Vec<(String, String)>>>;

/// A task whose agent is done, its reviewers played by `script`, on a clock that moves only while the board waits. Each
/// time it does, the reviewer's screen is `screen` of the time since its program started; `ends`: at that time, the
/// rest of its scripted turn comes. The task as the review left it, how long that took, and what it said meanwhile.
fn reviewed(w: &World, script: Vec<Value>, screen: impl Fn(i64) -> String + 'static, ends: i64) -> (Obj, i64, Said) {
    unsafe { std::env::set_var("HERDR_PROJECTS_POLL_MS", "5000"); std::env::set_var("HERDR_PROJECTS_READY_STEP_MS", "400") }
    w.script(json!({ "worker": [step(1)], "reviewer": script }));
    let id = w.add("Reviewed");
    let from = sw::clock::now();
    sw::clock::set(Some(from));
    // The world's word that every program is installed holds for ten minutes, and this clock goes further: then the real
    // ones would be looked for, which a machine need not have.
    let versions = sw::store::files::data_dir().join("versions.json");
    let mut all: Value = serde_json::from_str(&read(&versions)).unwrap();
    for v in all.as_object_mut().unwrap().values_mut() { v["at"] = json!(from + 24 * 60 * MIN); }
    std::fs::write(&versions, all.to_string()).unwrap();
    let (fake, said, of): (_, Said, _) = (w.fake.clone(), Rc::default(), id.clone());
    let (heard, mut on) = (said.clone(), (String::new(), from));
    sw::clock::meanwhile(move || {
        let t = task(&of);
        let now = (t.t("stage"), t.t("msg"));
        if heard.borrow().last() != Some(&now) { heard.borrow_mut().push(now); }
        let pane = t.at("link").at("reviewer").t("pane");
        let Some(pi) = fake.st.borrow().arr("panes").iter().position(|p| !pane.is_empty() && p.s("pane_id") == pane && p.at("agent").is_object()) else { return };
        if fake.st.borrow()["panes"][pi].at("agent").b("silent") { return; } // it draws nothing more (agents.rs)
        let term = fake.st.borrow()["panes"][pi].t("terminal_id");
        if on.0 != term { on = (term, sw::clock::now()); }
        let ran = sw::clock::now() - on.1;
        fake.st.borrow_mut()["panes"][pi]["agent"]["screen"] = json!(screen(ran));
        if ends > 0 && ran >= ends { agents::go_on(&fake, pi); }
    });
    delegate(&id);
    let t = settle(&id);
    (t, sw::clock::now() - from, said)
}
fn passed(t: &Obj) { assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure")); }
fn msgs(said: &Said) -> Vec<String> { said.borrow().iter().map(|s| s.1.clone()).collect() }
/// Words that never change, beside a spinner, a timer and a token count that do.
fn frozen(ms: i64) -> String { format!("Starting up\n{} Working ({}s · {}.{}k tokens)\n", ["⠋", "⠙", "⠹"][(ms / 5000 % 3) as usize], ms / 1000, ms / 9000, ms / 5000 % 10) }

#[test]
fn a_reviewer_with_an_empty_screen_is_ended_after_90_seconds_and_started_once_more_as_the_same_review() {
    let w = world_with(Opts { repo: true, settings: json!({ "reviewer.agent": "codex" }), ..Default::default() });
    let (t, took, said) = reviewed(&w, vec![json!({ "status": "working" }), pass()], |_| " \n\n".into(), 0);
    passed(&t);
    assert_eq!(starts(&w), vec!["codex", "codex"]);
    assert!((90_000..3 * MIN).contains(&took), "{took}");
    // The one that showed nothing reviewed nothing: the second made review 1, and no failed review is kept.
    assert_eq!(review_round(&t), 1);
    assert_eq!(review_history(&t).iter().map(|e| (e.i("round"), e.b("error"))).collect::<Vec<_>>(), vec![(1, false)]);
    assert!(msgs(&said).iter().any(|m| m == "The reviewer was started again: its screen stayed empty for 90 seconds"), "{said:?}");
}

#[test]
fn a_reviewer_that_stands_still_twice_hands_over_to_reviewer_fallback() {
    let w = world_with(Opts { repo: true, settings: json!({ "reviewer.agent": "codex", "reviewer.fallback": "claude" }), ..Default::default() });
    let still = json!({ "status": "working" });
    let (t, took, said) = reviewed(&w, vec![still.clone(), still, pass()], frozen, 0);
    passed(&t);
    assert_eq!(starts(&w), vec!["codex", "codex", "claude"]);
    assert!((10 * MIN..12 * MIN).contains(&took), "{took}"); // five minutes each
    assert_eq!(handovers(&t).iter().map(handover_line).collect::<Vec<_>>(), vec!["claude took over the review from codex: its screen stood still for 5 minutes, still after 2 tries"]);
    assert_eq!((review_round(&t), review_history(&t).len()), (1, 1));
    assert!(msgs(&said).iter().any(|m| m == "The reviewer was started again: its screen stood still for 5 minutes"), "{said:?}");
}

#[test]
fn with_nobody_to_take_over_the_review_fails_and_says_why_with_no_round_counted() {
    let w = world_with(Opts { repo: true, settings: json!({ "reviewer.agent": "codex" }), ..Default::default() });
    let still = json!({ "status": "working" });
    let (t, took, _) = reviewed(&w, vec![still.clone(), still], frozen, 0);
    assert_eq!((t.s("stage"), starts(&w).len()), ("failed", 2), "{}", t.s("msg"));
    assert!(took < 12 * MIN, "{took}");
    assert_eq!(t.s("msg"), "Review failed: the reviewer's screen stood still for 5 minutes, also when started again. Retry the task to review again");
    assert!(t.at("failure").s("detail").contains("The reviewer's screen when the review ended:\nStarting up"), "{}", t.at("failure"));
    assert_eq!((t.i("reviewRound"), review_history(&t).len()), (0, 0));
}

#[test]
fn a_reviewer_that_is_slow_but_moves_is_left_alone() {
    let w = world_with(Opts { repo: true, settings: json!({ "reviewer.agent": "codex" }), ..Default::default() });
    // An empty screen for a minute, then new words every four minutes.
    let screen = |ms: i64| if ms < MIN { String::new() } else { format!("Reading {}\n", ["alpha", "bravo", "charlie", "delta", "echo"][(ms / (4 * MIN)) as usize % 5]) };
    let (t, took, _) = reviewed(&w, vec![json!({ "status": "working", "then": pass(), "after": 0 })], screen, 15 * MIN);
    passed(&t);
    assert_eq!(starts(&w).len(), 1);
    assert!(took >= 15 * MIN, "{took}");
}

#[test]
fn one_whose_saved_turn_shows_work_may_stand_still_as_long_as_review_timeout_allows() {
    let w = cut_world("30", json!({ "reviewer.agent": "claude" }));
    // It said something and waits for a helper: a long build, not a word on the screen.
    let back = json!({ "verdict": pass()["verdict"], "ends": "claude-helper-back-made", "hook": true });
    let (t, took, _) = reviewed(&w, vec![json!({ "ends": "claude-helper-running-made", "hook": true, "then": back, "after": 0 })], frozen, 12 * MIN);
    passed(&t);
    assert_eq!(starts(&w).len(), 1);
    assert!(took >= 12 * MIN, "{took}");
}

#[test]
fn a_program_whose_conversation_is_not_read_is_at_work_once_its_screen_moved_after_the_brief() {
    let w = world_with(Opts { repo: true, settings: json!({ "reviewer.agent": "opencode" }), ..Default::default() });
    let screen = |ms: i64| if ms < MIN { "Your brief\n".into() } else { "Running the tests\n".into() };
    let (t, took, _) = reviewed(&w, vec![json!({ "status": "working", "then": pass(), "after": 0 })], screen, 12 * MIN);
    passed(&t);
    assert_eq!(starts(&w).len(), 1);
    assert!(took >= 12 * MIN, "{took}");
}

#[test]
fn a_reviewer_that_shows_a_dialog_still_needs_you_however_long() {
    let w = world_with(Opts { repo: true, settings: json!({ "reviewer.agent": "codex" }), ..Default::default() });
    let dialog = |_| "Allow this command?\n1. Yes\n2. No\n".to_string();
    let (t, took, said) = reviewed(&w, vec![json!({ "status": "blocked", "then": pass(), "after": 0 })], dialog, 12 * MIN);
    passed(&t);
    assert_eq!(starts(&w).len(), 1);
    assert!(took >= 12 * MIN, "{took}");
    assert!(said.borrow().contains(&("reviewneeds".into(), "The reviewer shows a dialog: open it and answer".into())), "{said:?}");
}

/// A review whose first reviewers, of `kind`, are silent `times` times and show only `shows` (None: their launch line);
/// whoever comes after them passes the work.
fn silent(kind: &str, times: i64, shows: Option<&str>, other: &str) -> (World, Obj, i64, Said) {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "pi", "reviewer.agent": kind, "reviewer.fallback": other }), ..Default::default() });
    w.patch(|s| { s["silent"] = json!({ kind: times }); if let Some(x) = shows { s["silentShows"] = json!(x); } });
    let (t, took, said) = reviewed(&w, vec![pass()], |_| "Reading\n".into(), 0);
    (w, t, took, said)
}
fn counted_once(t: &Obj) { assert_eq!((review_round(t), review_history(t).iter().map(|e| e.b("error")).collect::<Vec<_>>()), (1, vec![false])); }

#[test]
fn a_program_that_draws_nothing_from_its_start_is_started_again_after_90_seconds() {
    // Its launch line still on the screen, or the screen cleared: herdr's `idle` (claude) and its start timeout (codex).
    for (kind, shows) in [("codex", None), ("codex", Some("")), ("claude", None), ("claude", Some("\n"))] {
        let (w, t, took, said) = silent(kind, 1, shows, "none");
        passed(&t);
        assert_eq!(starts(&w), vec![kind, kind], "{shows:?}");
        assert!((90_000..110_000).contains(&took), "{kind} {shows:?}: {took}");
        counted_once(&t);
        assert!(msgs(&said).iter().any(|m| m == "The reviewer was started again: its screen stayed empty for 90 seconds"), "{kind} {shows:?}: {said:?}");
    }
}

#[test]
fn a_program_silent_from_its_start_twice_hands_over_empty_or_frozen() {
    for (kind, other) in [("codex", "claude"), ("claude", "codex")] {
        for (shows, why, most) in [(None, "stayed empty for 90 seconds", 4 * MIN), (Some("Starting up\n"), "stood still for 5 minutes", 13 * MIN)] {
            let (w, t, took, _) = silent(kind, 2, shows, other);
            passed(&t);
            assert_eq!(starts(&w), vec![kind, kind, other], "{shows:?}");
            assert_eq!(handovers(&t).iter().map(handover_line).collect::<Vec<_>>(), vec![format!("{other} took over the review from {kind}: its screen {why}, still after 2 tries")]);
            assert!(took < most, "{kind} {shows:?}: {took}");
            counted_once(&t);
        }
    }
}

#[test]
fn a_start_that_times_out_on_a_screen_that_says_why_fails_at_once_as_before() {
    let (w, t, took, _) = silent("codex", 1, Some("Welcome to Codex\n> 1. Sign in with ChatGPT\n"), "none");
    assert_eq!((t.s("stage"), starts(&w).len()), ("failed", 1), "{}", t.s("msg"));
    assert!(t.at("failure").s("detail").contains("odex is not logged in"), "{}", t.at("failure"));
    assert!(took < 90_000, "{took}");
}

#[test]
fn a_live_reviewer_that_does_not_take_its_brief_still_says_so() {
    let w = world_with(Opts { repo: true, settings: json!({ "reviewer.agent": "claude" }), ..Default::default() });
    // The text sits in its box, enter does nothing, and its screen goes on moving.
    w.patch(|s| s["deaf"] = json!(99));
    let screen = |ms: i64| format!("Tip: {}\n", ["alpha", "bravo", "charlie"][(ms / 20_000 % 3) as usize]);
    let fake = w.fake.clone();
    w.during(REVIEWER, move || { fake.st.borrow_mut()["swallow"] = json!(1); });
    let (t, took, _) = reviewed(&w, vec![pass()], screen, 0);
    assert_eq!((t.s("stage"), starts(&w).len()), ("failed", 1), "{}", t.s("msg"));
    assert!(t.at("failure").s("detail").contains("its brief sits unsent in its box"), "{}", t.at("failure"));
    assert!(took < 3 * MIN, "{took}");
}
