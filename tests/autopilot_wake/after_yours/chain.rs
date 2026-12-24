//! Its own tasks chained behind one queued after yours (`autopilot.afterYours`): they hold no slot of
//! `autopilot.tasksAtOnce` either, however the chain came to be, so they never keep the first from starting, and each
//! starts within the limit.
use super::*;

/// Each of `ids` in turn is the only one started, the ones after it not yet; then it is done.
fn one_after_another(w: &World, co: &Co, ids: &[&String]) {
    for (n, id) in ids.iter().enumerate() {
        housekeep(w); housekeep(w);
        assert_eq!(stage(id), "starting", "{id}: {:?}", ids.iter().map(|i| stage(i)).collect::<Vec<_>>());
        for next in &ids[n + 1..] { assert!(["after", "queued"].contains(&stage(next).as_str()), "{next}: {}", stage(next)); }
        assert_eq!(under(co), 1);
        to(id, "done");
    }
}

#[test]
fn its_own_tasks_chained_behind_one_queued_after_yours_hold_no_slot_either_so_the_first_can_start() {
    for at_once in ["1", "2"] {
        let w = pilot_world();
        let a = yours(&w, "Yours");
        let co = in_wake(&w, &[YES[0], YES[1], "--autopilot.tasksAtOnce", at_once]);
        let one = queued("One", &a); let two = queued("Two", &one); let three = queued("Three", &two);
        assert_eq!(under(&co), 0);
        assert!(show().contains(&format!("{} (queued after {})", short(&three), short(&two))), "{}", show());
        in_pane(&w, "");
        to(&a, "done");
        one_after_another(&w, &co, &[&one, &two, &three]);
    }
}

#[test]
fn several_chained_behind_the_same_one_start_within_the_limit_too() {
    let w = pilot_world();
    let a = yours(&w, "Yours");
    let co = in_wake(&w, &[YES[0], YES[1], "--autopilot.tasksAtOnce", "1"]);
    let one = queued("One", &a);
    sw::clock::advance(1000); let two = queued("Two", &one);
    sw::clock::advance(1000); let three = queued("Three", &one);
    in_pane(&w, "");
    to(&a, "done");
    one_after_another(&w, &co, &[&one, &two, &three]);
}

#[test]
fn a_chain_already_there_when_its_first_task_is_put_after_yours_does_not_hold_it_up() {
    // put after yours by the wake, and with the setting turned off since a follow-up more
    let w = pilot_world();
    let a = yours(&w, "Yours");
    let co = in_wake(&w, &[YES[0], YES[1], "--autopilot.tasksAtOnce", "3"]);
    let own = ok(&["add", "Own", "--repo", "proj"]).split(':').next().unwrap().to_string();
    let one = queued("One", &own); let two = queued("Two", &one);
    assert_eq!(under(&co), 3);
    ok(&["after", &one, &a]);
    in_pane(&w, ""); housekeep(&w);
    assert_eq!(under(&co), 1, "neither holds a slot now");
    ok(&["autopilot", "on", "--project", "proj", "--autopilot.afterYours", "no", "--autopilot.tasksAtOnce", "1"]);
    in_pane(&w, &pane_of(&co));
    let three = queued("Three", &two);
    in_pane(&w, "");
    // and one you chained yourself, through a task of yours
    let b = w.add("Yours too"); sw::store::tasks::set(&b, json!({ "stage": "after", "after": [one], "link": { "socket": w.socket } })).unwrap();
    ok(&["after", &three, &b]);
    assert_eq!(under(&co), 1);
    to(&a, "done"); to(&own, "done");
    for id in [&one, &two] { housekeep(&w); housekeep(&w); assert_eq!(stage(id), "starting", "{id}"); to(id, "done"); }
    to(&b, "done"); housekeep(&w); housekeep(&w);
    assert_eq!(stage(&three), "starting");
}
