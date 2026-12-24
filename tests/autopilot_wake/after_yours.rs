//! `autopilot.afterYours`: with `yes`, a wake's turn may queue a task of its own after tasks of yours in its area
//! (`add --after`, `after`, `delegate --after`). It counts as added that day, holds no slot of `autopilot.tasksAtOnce`
//! while it waits, and starts only into a free one: several that become free together go one by one, the first added
//! first. One of yours that went wrong keeps it waiting for you, and no command of a wake starts it past that. With
//! `no` it is as it was: refused on an add that starts at once and on `after`, the refusal naming the setting.
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::coordinator::co::Co;
use sw::json::*;

/// Its own tasks chained behind one queued after yours.
mod chain;

const YES: [&str; 2] = ["--autopilot.afterYours", "yes"];
/// On, its wake typed in and its turn still going: what follows runs in its pane, in that turn.
fn in_wake(w: &World, extra: &[&str]) -> Co {
    let co = proj(w);
    w.script(json!({ "coordinator": [{ "status": "working" }, { "status": "working" }, { "status": "working" }] }));
    let mut a = vec!["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none"];
    a.extend_from_slice(extra);
    ok(&a); tick(w);
    in_pane(w, &pane_of(&co));
    assert!(sw::autopilot::turn::autopilot_turn(&co));
    co
}
fn housekeep(w: &World) { sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes); }
fn stage(id: &str) -> String { task(id).t("stage") }
fn to(id: &str, stage: &str) { sw::store::tasks::set(id, json!({ "stage": stage })).unwrap(); }
/// A task of yours that an agent is on.
fn yours(w: &World, title: &str) -> String { let id = w.add(title); to(&id, "working"); id }
/// Added in the wake, after `after`: its id.
fn queued(title: &str, after: &str) -> String {
    let said = ok(&["add", title, "--repo", "proj", "--after", after]);
    let id = said.split(':').next().unwrap().to_string();
    assert!(said.contains("it is queued after"), "{said}");
    assert_eq!(stage(&id), "after");
    id
}
fn under(co: &Co) -> usize { sw::autopilot::limits::today(co, &record(co), &sw::autopilot::limits::board_tasks(), sw::clock::now()).under_way }
fn show() -> String { ok(&["autopilot", "show", "--project", "proj"]) }
/// A second repo the board knows, with a task of yours in it.
fn elsewhere(w: &World) -> String {
    let other = w.base.join("other");
    std::fs::create_dir_all(&other).unwrap();
    git(&other, &["init", "-q", "-b", "main"]); std::fs::write(other.join("b.txt"), "one\n").unwrap(); git(&other, &["add", "-A"]); git(&other, &["commit", "-qm", "init"]);
    let id = sw::actions::filing::add(&other, "Theirs", Default::default()).unwrap().t("id");
    to(&id, "working");
    id
}

#[test]
fn off_an_add_after_a_task_of_yours_is_refused_and_names_the_setting() {
    let w = pilot_world();
    let a = yours(&w, "Yours");
    let co = in_wake(&w, &[]);
    let r = refused(&["add", "Next", "--repo", "proj", "--after", &a]);
    assert!(r.contains(&format!("add --after {a}. A task it adds waits only for its own tasks")) && r.contains("autopilot.afterYours yes would"), "{r}");
    assert_eq!(record(&co).i("added"), 0);
    // after one of its own it is as it was: queued, and it holds a slot from its adding
    let own = ok(&["add", "Own", "--repo", "proj"]).split(':').next().unwrap().to_string();
    let next = queued("Chained", &own);
    assert_eq!(under(&co), 2);
    let r = refused(&["after", &next, &a]);
    assert!(r.contains("Refused in an autopilot wake: after") && r.contains("autopilot.afterYours yes would"), "{r}");
    assert!(show().contains("\nMay wait for: only its own tasks on an add (autopilot.afterYours no; what a delegate --after names is not checked)\n"), "{}", show());
    in_pane(&w, "");
}

#[test]
fn on_a_task_queued_after_yours_is_its_own_holds_no_slot_and_starts_by_itself() {
    let w = pilot_world();
    let (a, b) = (yours(&w, "Yours"), yours(&w, "Yours too"));
    let co = in_wake(&w, &[YES[0], YES[1], "--autopilot.tasksAtOnce", "1"]);
    let before = task(&a);
    let next = queued("Next", &format!("{a},{b}"));
    assert_eq!(task(&a), before, "nothing changes on the task it waits for");
    assert_eq!(task(&next).at("autopilot").s("coordinator"), "project:proj");
    assert_eq!((record(&co).i("added"), under(&co)), (1, 0), "counted as added, no slot while it waits");
    let s = show();
    assert!(s.contains("\nMay wait for: its own tasks and yours in its area\n"), "{s}");
    assert!(s.contains(&format!("Queued after the human's tasks, or behind one that is (no slot until they start): {}", short(&next))), "{s}");
    // the wait gives it no right over the task it waits for
    for c in [vec!["approve", &a], vec!["retry", &a], vec!["stop", &a], vec!["tell", &a, "hi"], vec!["finish", &a], vec!["archive", &a]] { refused(&c); }
    // a slot is still there for a task that starts now; with it taken, one more may still be queued, none started
    ok(&["add", "Now", "--repo", "proj"]);
    assert!(refused(&["add", "Also now", "--repo", "proj"]).contains("tasks at once are full"));
    // `--delegate` or not is the same here
    let said = ok(&["add", "Third", "--repo", "proj", "--after", &a, "--delegate"]);
    assert!(said.contains("it is queued after"), "{said}");
    in_pane(&w, "");
    to(&a, "done"); housekeep(&w);
    assert_eq!(stage(&next), "after", "one of the two is not done");
}

#[test]
fn without_start_at_once_it_is_only_a_condition_until_it_is_delegated() {
    let w = pilot_world();
    let a = yours(&w, "Yours");
    let co = in_wake(&w, &[YES[0], YES[1], "--autopilot.startAtOnce", "no", "--autopilot.tasksAtOnce", "1"]);
    let said = ok(&["add", "Later", "--repo", "proj", "--after", &a]);
    assert!(said.contains("once it is delegated"), "{said}");
    let id = said.split(':').next().unwrap().to_string();
    assert_eq!(stage(&id), "todo");
    ok(&["add", "Now", "--repo", "proj", "--delegate"]);
    // its slot is taken: queued after yours all the same
    assert!(ok(&["delegate", &id]).contains("it is queued after"));
    assert_eq!((stage(&id).as_str(), under(&co)), ("after", 1));
    in_pane(&w, "");
}

#[test]
fn after_sets_and_changes_the_wait_of_its_own_tasks_only() {
    let w = pilot_world();
    let (a, b) = (yours(&w, "Yours"), yours(&w, "Yours too"));
    let co = in_wake(&w, &YES);
    let own = ok(&["add", "Own", "--repo", "proj"]).split(':').next().unwrap().to_string();
    let next = queued("Next", &own);
    assert_eq!(under(&co), 2, "after its own: a slot, as ever");
    assert!(ok(&["after", &next]).contains("waits for"));
    assert!(ok(&["after", &next, &a]).contains("it starts by itself once that is done"));
    assert_eq!(under(&co), 1);
    ok(&["after", &next, &b]);
    assert_eq!(task(&next).at("after"), &json!([b]));
    // a circle and an unknown id are refused as ever, and so is a task of yours
    let r = refused(&["after", &a, &b]); assert!(r.contains("only on the tasks it added"), "{r}");
    assert!(refused(&["after", &next, "proj/99"]).contains("it cannot be waited for"));
    in_pane(&w, ""); sw::store::tasks::set(&b, json!({ "after": [next] })).unwrap(); in_pane(&w, &pane_of(&co));
    assert!(refused(&["after", &next, &b]).contains("tasks would wait on each other"));
    in_pane(&w, "");
}

#[test]
fn a_task_outside_its_area_or_of_another_autopilot_is_refused_also_when_on() {
    let w = pilot_world();
    let (a, far, piloted) = (yours(&w, "Yours"), elsewhere(&w), yours(&w, "Another autopilot's"));
    sw::store::tasks::set(&piloted, json!({ "autopilot": { "coordinator": "main", "machine": "" } })).unwrap();
    let co = in_wake(&w, &YES);
    let next = queued("Next", &a);
    for cmd in [vec!["add", "More", "--repo", "proj", "--after", &far], vec!["after", &next, &far], vec!["delegate", &next, "--after", &far]] {
        let r = refused(&cmd);
        assert!(r.contains(&format!("--after {far}")) && r.contains("outside its area"), "{r}");
    }
    let r = refused(&["add", "More", "--repo", "proj", "--after", &piloted]);
    assert!(r.contains("another coordinator's autopilot"), "{r}");
    assert!(refused(&["add", "More", "--repo", "proj", "--after", "proj/99"]).contains("it cannot be waited for"));
    assert_eq!(record(&co).i("added"), 1, "a refused add adds nothing");
    in_pane(&w, "");
}

#[test]
fn a_queued_task_counts_against_the_days_limit() {
    let w = pilot_world();
    let a = yours(&w, "Yours");
    let co = in_wake(&w, &[YES[0], YES[1], "--autopilot.tasksPerDay", "2"]);
    queued("One", &a); queued("Two", &a);
    let r = refused(&["add", "Three", "--repo", "proj", "--after", &a]);
    assert!(r.contains("Today's tasks are used: 2 of 2 added"), "{r}");
    assert_eq!(record(&co).i("added"), 2);
    in_pane(&w, "");
}

#[test]
fn two_that_become_free_together_start_one_by_one_within_the_tasks_at_once_the_first_added_first() {
    let w = pilot_world();
    let a = yours(&w, "Yours");
    let co = in_wake(&w, &[YES[0], YES[1], "--autopilot.tasksAtOnce", "1"]);
    let one = queued("One", &a);
    sw::clock::advance(1000);
    let two = queued("Two", &a);
    in_pane(&w, "");
    to(&a, "done"); housekeep(&w);
    assert_eq!((stage(&one).as_str(), stage(&two).as_str()), ("starting", "queued"));
    assert_eq!(under(&co), 1);
    let r = row(&two);
    assert_eq!(sw::shown::queue::words(&r), "waiting for a slot of its autopilot");
    housekeep(&w);
    assert_eq!(stage(&two), "queued", "its limit still holds");
    // still in the wake's turn, dropping a wait that is over is no way past the limit
    in_pane(&w, &pane_of(&co));
    for cmd in [vec!["after", &two, "--clear"], vec!["after", &two, &a]] { let said = ok(&cmd); assert!(said.contains("so it is waiting for a slot of its autopilot"), "{said}"); assert_eq!((stage(&two).as_str(), under(&co)), ("queued", 1), "{cmd:?}"); }
    assert!(refused(&["delegate", &two, "--now"]).contains("tasks at once are full"));
    in_pane(&w, "");
    // the first is over: the next goes on by itself
    to(&one, "done"); housekeep(&w);
    assert_eq!(stage(&two), "starting");
    assert_eq!(under(&co), 1);
}

#[test]
fn one_held_for_a_slot_keeps_its_attempts_unmade_and_starts_at_once_on_your_word() {
    let w = pilot_world();
    let a = yours(&w, "Yours");
    let co = in_wake(&w, &[YES[0], YES[1], "--autopilot.tasksAtOnce", "1"]);
    let (now, next, other) = (ok(&["add", "Now", "--repo", "proj"]).split(':').next().unwrap().to_string(), queued("Next", &a), queued("Other", &a));
    in_pane(&w, "");
    // your word is not held to autopilot's limit
    ok(&["delegate", &other, "--now"]);
    assert_eq!((stage(&other).as_str(), under(&co)), ("starting", 2));
    sw::store::tasks::set(&next, json!({ "settings": { "attempts.by": 2 } })).unwrap();
    to(&a, "done"); housekeep(&w);
    assert_eq!((stage(&next).as_str(), task(&next).arr("attempts").len()), ("queued", 0));
    to(&now, "done"); to(&other, "done"); housekeep(&w);
    assert_eq!((stage(&next).as_str(), task(&next).arr("attempts").len()), ("attempts", 2));
    assert_eq!(under(&co), 1);
    // one held for a slot starts on your word too
    let b = yours(&w, "Yours too"); in_pane(&w, &pane_of(&co)); let last = queued("Last", &b); in_pane(&w, "");
    to(&b, "done"); housekeep(&w);
    assert_eq!(stage(&last), "queued");
    ok(&["delegate", &last]);
    assert_eq!(stage(&last), "queued", "delegated again, it keeps its place under the limit");
    ok(&["delegate", &last, "--after", "none"]);
    assert_eq!((stage(&last).as_str(), under(&co)), ("starting", 2));
}

#[test]
fn after_one_of_yours_that_failed_it_waits_for_you_and_no_command_of_a_wake_starts_it() {
    for (wrong, why) in [("failed", "failed"), ("stopped", "was stopped"), ("archived", "was archived without being done")] {
        let w = pilot_world();
        let (a, b) = (yours(&w, "Yours"), yours(&w, "Yours too"));
        let co = in_wake(&w, &YES);
        let own = ok(&["add", "Own", "--repo", "proj"]).split(':').next().unwrap().to_string();
        let next = queued("Next", &a);
        // not done yet: neither `--now` nor a wait it leaves out starts it
        for cmd in [vec!["delegate", &next, "--now"], vec!["after", &next, "--clear"], vec!["delegate", &next, "--after", "none"]] {
            let r = refused(&cmd);
            assert!(r.contains(&short(&a)) && r.contains("the human's"), "{cmd:?}: {r}");
        }
        if wrong == "archived" { sw::store::tasks::set(&a, json!({ "stage": "working", "archivedAt": sw::clock::now() })).unwrap(); } else { to(&a, wrong); }
        housekeep(&w);
        assert_eq!((stage(&next).as_str(), task(&next).t("afterBlocked")), ("after", format!("{} {why}", short(&a))));
        assert_eq!(row(&next).s("state"), "blocked", "it waits for you");
        for cmd in [vec!["delegate", &next, "--now"], vec!["after", &next, "--clear"], vec!["after", &next, &b], vec!["after", &next, &own], vec!["delegate", &next, "--after", &b], vec!["delegate", &next, "--after", "none"], vec!["retry", &next]] { refused(&cmd); }
        ok(&["stop", &next]); // to do again: the condition stays
        refused(&["after", &next, "--clear"]); refused(&["delegate", &next, "--now"]);
        assert!(ok(&["delegate", &next]).contains("waits for you"));
        assert_eq!(stage(&next), "after");
        // the setting turned off since: still not past it
        in_pane(&w, ""); ok(&["autopilot", "on", "--project", "proj", "--autopilot.afterYours", "no"]); in_pane(&w, &pane_of(&co));
        refused(&["delegate", &next, "--now"]);
        in_pane(&w, "");
        // you may
        ok(&["delegate", &next, "--now"]);
        assert_eq!(stage(&next), "starting");
    }
}

#[test]
fn the_setting_is_yours_alone_and_queued_work_of_its_own_keeps_it_from_counting_as_idle() {
    let w = pilot_world();
    let a = yours(&w, "Yours");
    let co = in_wake(&w, &YES);
    assert!(refused(&["set", "autopilot.afterYours", "yes", "--project-coordinator", "proj"]).contains("cannot change settings"));
    let idle = || sw::autopilot::idle::idle(&co, &record(&co), &sw::autopilot::limits::board_tasks(), sw::clock::now());
    assert!(idle());
    queued("Next", &a);
    assert!(!idle(), "it has work queued");
    in_pane(&w, "");
    ok(&["set", "autopilot.afterYours", "no", "--project-coordinator", "proj"]);
}

#[test]
fn off_what_a_delegate_names_is_not_checked_as_before_and_show_says_so() {
    let w = pilot_world();
    let a = yours(&w, "Yours");
    let co = in_wake(&w, &["--autopilot.startAtOnce", "no"]);
    let id = ok(&["add", "Own", "--repo", "proj"]).split(':').next().unwrap().to_string();
    assert!(ok(&["delegate", &id, "--after", &a]).contains("it is queued after"));
    assert!(ok(&["add", "Own too", "--repo", "proj", "--delegate", "--after", &a]).contains("it is queued after"));
    assert_eq!(under(&co), 2, "each holds a slot while it waits, as before");
    assert!(show().contains("\nMay wait for: any task, on an add or a delegate --after, not checked (autopilot.afterYours no)\n"), "{}", show());
    in_pane(&w, "");
}
