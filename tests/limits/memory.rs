//! limit.memory: a process of a task that holds more than its limit is ended, its agent told once and the task goes on;
//! under it nothing happens; never the agent's own program, nor a process id that means another process by now; `none`
//! turns it off; the same command three times in one run stops the task; and the setting: its values and its places.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::json::*;
use sw::limits::memory::look;
use sw::memory::GB;
use sw::store::settings::{change::set_value, lookup::Scope};

/// A task whose agent (pid 1) is at work, with a command of its own (pid 3, `child`) or an MCP server (pid 2, `helper`).
fn at_work(w: &World, flags: Value) -> String {
    w.script(json!({ "worker": vec![json!({ "status": "working" }); 9] }));
    let id = w.add("Long check");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    in_pane(w, t.at("link").s("pane"), flags);
    id
}
fn in_pane(w: &World, pane: &str, flags: Value) { w.patch(|s| { let p = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == pane).unwrap(); for (k, v) in flags.as_object().unwrap() { p[k] = v.clone(); } }); }
/// The process holds so many GB; run anew: another process of the same id.
fn holds(w: &World, pid: i64, gb: u64) { w.patch(|s| { s["held"] = json!({ pid.to_string(): gb * GB }); }); }
fn run_again(w: &World, pid: i64, born: &str) { w.patch(|s| { s["killed"] = json!([]); s["born"] = json!({ pid.to_string(): born }); }); }
fn killed(w: &World) -> Vec<i64> { w.state().arr("killed").iter().filter_map(|v| v.as_i64()).collect() }
fn limit(v: &str, at: &Scope) { set_value("limit.memory", &json!(v), at).unwrap(); }
fn told(w: &World, id: &str) -> Vec<String> { prompts(w, task(id).at("link").s("pane")).into_iter().filter(|p| p.contains("limit.memory")).collect() }
/// The events `board.notify` was told by a pass, in order.
fn notified(id: &str) -> Vec<String> {
    sw::notify::notify_pass(&[task(id)]);
    sw::runner::JOBS.with(|j| { let mut j = j.borrow_mut(); let (n, rest): (Vec<_>, Vec<_>) = j.drain(..).partition(|x| x.0 == "notify"); *j = rest; n.into_iter().flat_map(|x| x.2).filter_map(|e| e.strip_prefix("HERDR_PROJECTS_EVENT=").map(String::from)).collect() })
}

#[test]
fn a_command_over_the_limit_is_ended_the_agent_is_told_once_and_the_task_goes_on() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "tell-me" }), ..Default::default() });
    let id = at_work(&w, json!({ "child": true, "helper": true }));
    limit("16g", &Scope::you());
    holds(&w, 3, 16); look();
    assert!(killed(&w).is_empty() && told(&w, &id).is_empty() && task(&id).at("memory").is_null(), "at its limit, not over it");
    holds(&w, 3, 172); look();
    assert_eq!(killed(&w), vec![3], "only the command: not the agent (1), not its MCP server (2)");
    let t = told(&w, &id);
    assert_eq!(t.len(), 1);
    assert!(t[0].contains("The board ended a program you started, because it took too much memory: `sleep 600` held 172 GB, and one process of this task may hold at most 16 GB (limit.memory)."), "{}", t[0]);
    assert!(t[0].contains("before you run it again"), "{}", t[0]);
    let r = row(&id);
    assert_eq!((r.t("stage"), r.t("state"), r.at("limits").t("near")), ("working".into(), "working".into(), "Ended sleep 600 at 172 GB".into()));
    let d = sw::actions::finish_line::details(&id).unwrap().at("limits").at("memory").clone();
    assert_eq!((d.t("limit"), d.t("is"), d.arr("ended").len(), d.arr("ended")[0].t("command"), d.arr("ended")[0].t("held")), ("16g".into(), "16 GB".into(), 1, "sleep 600".into(), "172 GB".into()));
    assert_eq!((notified(&id), notified(&id)), (vec!["memory limit".to_string()], vec![]), "told once");
    look(); look();
    assert_eq!((killed(&w).len(), told(&w, &id).len(), task(&id).s("stage")), (1, 1, "working"));
    // the next one is told again, also right after the first
    run_again(&w, 3, "later"); look();
    assert_eq!((told(&w, &id).len(), notified(&id)), (2, vec!["memory limit".to_string()]));
    assert_eq!(row(&id).at("limits").s("near"), "Ended sleep 600 at 172 GB, 2 times");
}

#[test]
fn what_the_agent_s_mcp_server_holds_counts_too() {
    let w = world();
    let id = at_work(&w, json!({ "helper": true }));
    holds(&w, 2, 4096); look(); // `auto`, the built-in value: half of whatever machine runs this
    assert_eq!((killed(&w), told(&w, &id).len()), (vec![2], 1));
}

#[test]
fn the_agent_s_own_program_is_never_ended_only_said_and_notified_once() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.notify": "tell-me", "limit.memory": "16g" }), ..Default::default() });
    let id = at_work(&w, json!({ "child": true }));
    holds(&w, 1, 20); look(); look();
    assert!(killed(&w).is_empty() && told(&w, &id).is_empty());
    assert_eq!(row(&id).at("limits").s("near"), "claude itself holds 20 GB, over 16 GB");
    assert_eq!(sw::actions::finish_line::details(&id).unwrap().at("limits").at("memory").at("own").s("held"), "20 GB");
    assert_eq!((notified(&id), notified(&id)), (vec!["memory limit".to_string()], vec![]));
    holds(&w, 1, 2); look();
    assert!(row(&id).at("limits").is_null(), "said only while it is");
}

#[test]
fn a_process_id_that_means_another_process_by_now_is_not_touched() {
    let w = world_with(Opts { repo: true, settings: json!({ "limit.memory": "16g" }), ..Default::default() });
    let id = at_work(&w, json!({ "child": true }));
    holds(&w, 3, 172);
    // measured, and then, while herdr is asked whose it is, it ends and its id is given to another
    let fake = w.fake.clone();
    w.during("pane process-info", move || { fake.st.borrow_mut()["born"] = json!({ "3": "since" }); });
    look();
    assert!(killed(&w).is_empty() && told(&w, &id).is_empty() && task(&id).at("memory").is_null());
}

#[test]
fn none_turns_it_off_and_a_task_that_is_done_is_not_looked_at() {
    let w = world_with(Opts { repo: true, settings: json!({ "limit.memory": "none" }), ..Default::default() });
    let id = at_work(&w, json!({ "child": true }));
    holds(&w, 3, 4096); look();
    assert!(killed(&w).is_empty());
    limit("16g", &Scope::you());
    sw::store::tasks::patch(&id, |t| { t.put("stage", "done"); }).unwrap();
    let before = calls(&w).len();
    look();
    assert!(killed(&w).is_empty() && calls(&w).len() == before, "herdr is not even asked");
}

#[test]
fn the_limit_is_read_from_the_task_then_your_entry_for_the_repo_then_yours() {
    let w = world_with(Opts { repo: true, repo_settings: Some(json!({ "limit": { "memory": "1g" } })), ..Default::default() });
    let id = at_work(&w, json!({ "child": true }));
    let ends = |gb: u64, born: &str| { run_again(&w, 3, born); holds(&w, 3, gb); look(); !killed(&w).is_empty() };
    limit("8g", &Scope::you());
    assert!(!ends(8, "a") && ends(9, "b"), "yours; the repo's own file (1g) cannot say it");
    limit("20g", &Scope::repo("proj"));
    assert!(!ends(19, "c"), "your entry for the repo comes before it");
    limit("4g", &Scope::task(&task(&id)));
    assert!(ends(5, "d"), "and the task before both");
    // a value that is no size changes nothing, and the nearest right one is named
    let e = set_value("limit.memory", &json!("16 GB"), &Scope::you()).map(|f| text(&f.value)).unwrap_err().msg;
    assert!(e.contains("limit.memory is a size with a unit, such as 16g or 512m") && e.ends_with("Did you mean 16g?"), "{e}");
}

#[test]
fn the_same_command_ended_three_times_in_one_run_stops_the_task_with_its_work_kept() {
    let w = world_with(Opts { repo: true, settings: json!({ "limit.memory": "16g", "board.notify": "tell-me" }), ..Default::default() });
    let id = at_work(&w, json!({ "child": true }));
    let file = std::path::Path::new(task(&id).s("worktree")).join("half.txt");
    std::fs::write(&file, "half done\n").unwrap();
    for (n, born) in ["a", "b", "c"].iter().enumerate() {
        assert_eq!((task(&id).s("stage"), told(&w, &id).len()), ("working", n));
        run_again(&w, 3, born); holds(&w, 3, 20 + n as u64); look();
    }
    let r = row(&id);
    assert_eq!((r.t("stage"), r.t("state"), r.t("note")), ("stopped".into(), "blocked".into(), "stopped at its 16 GB memory limit: sleep 600 passed it 3 times".into()));
    assert_eq!((r.at("limitStop").t("what"), r.at("limitStop").t("role")), ("memory".into(), "agent".into()));
    assert_eq!((read(&file), told(&w, &id).len()), ("half done\n".into(), 2));
    assert_eq!(notified(&id), vec!["needs you".to_string()], "the stop, and no word of its own for the third");
    // a higher limit carries on by itself; nothing before that does
    let carry = |id: &str| { let _ = sw::actions::limits::carry_on(id, true); };
    let tick = |at: i64| sw::limits::tick::limits_tick(&sw::flow::live::board_for(&w.socket), sw::clock::now() + at, Some(&carry));
    w.patch(|s| { s["held"] = json!({}); });
    tick(5000); assert_eq!(task(&id).s("stage"), "stopped");
    limit("32g", &Scope::task(&task(&id))); tick(10000);
    assert_eq!((task(&id).s("stage"), task(&id).at("limitStop").is_null()), ("working", true));
    let last = prompts(&w, r.at("link").s("pane")).pop().unwrap();
    assert!(last.contains("The board stopped you because `sleep 600` was ended 3 times for holding more than 16 GB of memory (limit.memory).") && last.contains("The limit was raised: find what makes it grow"), "{last}");
    // a new run counts from the start
    assert_eq!(sw::limits::memory::record::same_command("target/debug/deps/tests-3f9a2c41d07b5e68  -q x"), "target/debug/deps/tests -q x", "a program built anew is the same command");
    assert_eq!(sw::limits::memory::record::same_command("/tmp/go-build123/b001/a.test"), "/tmp/go-build/b001/a.test");
    run_again(&w, 3, "d"); holds(&w, 3, 40); look();
    assert_eq!(task(&id).s("stage"), "working");
}

#[test]
fn three_commands_of_one_runner_are_three_commands_and_each_is_named_with_its_file() {
    let w = world_with(Opts { repo: true, settings: json!({ "limit.memory": "16g" }), ..Default::default() });
    let id = at_work(&w, json!({ "child": true }));
    let runs = |file: &str, born: &str| {
        w.patch(|s| s["lines"] = json!({ "3": format!("/usr/bin/python3 -X dev /venv/bin/pytest -q tests/{file}") }));
        run_again(&w, 3, born); holds(&w, 3, 20); look();
        row(&id).at("limits").t("near")
    };
    assert_eq!(runs("test_alpha.py", "a"), "Ended python3 dev …/pytest …/test_alpha.py at 20 GB");
    assert_eq!(runs("test_beta.py", "b"), "Ended python3 dev …/pytest …/test_beta.py at 20 GB");
    runs("test_gamma.py", "c");
    assert_eq!((task(&id).s("stage"), told(&w, &id).len()), ("working", 3));
    runs("test_beta.py", "d"); runs("test_beta.py", "e");
    assert_eq!(task(&id).s("msg"), "stopped at its 16 GB memory limit: python3 dev …/pytest …/test_beta.py passed it 3 times");
    let long = sw::limits::memory::words::named(&format!("node {}", "word ".repeat(40)));
    assert!(long.chars().count() <= 60 && long.ends_with('…'), "{long}");
}

#[test]
fn what_the_agent_left_running_is_ended_while_the_task_waits_which_goes_on_waiting() {
    for stage in ["asks", "approval", "failed", "nosummary", "plan", "reviewneeds", "stopped"] {
        let w = world_with(Opts { repo: true, settings: json!({ "limit.memory": "16g", "board.notify": "tell-me" }), ..Default::default() });
        let id = at_work(&w, json!({ "child": true }));
        sw::store::tasks::patch(&id, |t| { t.put("stage", stage); t.put("msg", "Where it stands"); }).unwrap();
        notified(&id); // where it stands is told
        holds(&w, 3, 172); look();
        assert_eq!((killed(&w), told(&w, &id).len()), (vec![3], 0), "{stage}: ended, its agent not woken");
        assert_eq!((notified(&id), notified(&id)), (vec!["memory limit".to_string()], vec![]), "{stage}: told once, and where it stands not again");
        let line = sw::shown::row_says::sentence(&row(&id)).text();
        assert!(line.ends_with("Ended sleep 600 at 172 GB"), "{stage}: {line}");
        // again and again: ended each time, and the task keeps what it waits with
        for born in ["b", "c", "d", "e"] { run_again(&w, 3, born); look(); assert_eq!(killed(&w), vec![3], "{stage}"); notified(&id); }
        let t = task(&id);
        assert_eq!((t.s("stage"), t.s("msg"), t.at("limitStop").is_null()), (stage, "Where it stands", true));
        assert!(notified(&id).is_empty());
        sw::store::tasks::patch(&id, |t| { t.put("stage", "working"); }).unwrap();
        look(); look();
        assert_eq!(told(&w, &id).len(), 1, "{stage}: told once it works again");
    }
}

#[test]
fn three_times_during_a_review_stops_the_review_and_carrying_on_reviews_again() {
    let w = world_with(Opts { repo: true, settings: json!({ "limit.memory": "16g" }), ..Default::default() });
    let id = at_work(&w, json!({}));
    // its review is under way: another agent of this world stands in for the reviewer, in a tab of its own
    let other = at_work(&w, json!({}));
    let pane = task(&other).at("link").t("pane");
    sw::store::tasks::patch(&other, |t| { t.put("stage", "done"); }).unwrap();
    let began = sw::clock::now();
    sw::store::tasks::patch(&id, |t| { t.put("stage", "reviewing"); t.put("reviewAt", began); t.obj_mut("link").put("reviewer", json!({ "kind": "claude", "pane": pane.clone() })); }).unwrap();
    let t = task(&id);
    in_pane(&w, &pane, json!({ "child": true }));
    run_again(&w, 3, "a"); holds(&w, 3, 20); look();
    let said = prompts(&w, &pane).pop().unwrap();
    assert!(said.starts_with("The board ended a program you started"), "the reviewer is told: {said}");
    for born in ["b", "c"] { run_again(&w, 3, born); look(); }
    let of_memory = |p: &str| prompts(&w, p).into_iter().filter(|p| p.contains("limit.memory")).count();
    assert_eq!(of_memory(t.at("link").s("pane")), 0, "the agent did not start it");
    let r = row(&id);
    assert_eq!((r.t("stage"), r.at("limitStop").t("role")), ("stopped".into(), "reviewer".into()));
    w.patch(|s| { s["held"] = json!({}); });
    assert!(sw::actions::limits::carry_on(&id, false).unwrap().msg.contains("it is reviewed again"));
    sw::runner::JOBS.with(|j| j.borrow_mut().clear());
}

#[test]
fn an_agent_at_rest_is_told_only_when_the_task_works_again() {
    let w = world_with(Opts { repo: true, settings: json!({ "limit.memory": "16g" }), ..Default::default() });
    let id = at_work(&w, json!({ "child": true }));
    let stage = |s: &str| { sw::store::tasks::patch(&id, |t| { t.put("stage", s); }).unwrap(); };
    stage("checking");
    holds(&w, 3, 20); look();
    assert_eq!((killed(&w), told(&w, &id).len()), (vec![3], 0), "ended, and its turn is not woken for it");
    stage("working"); look(); look();
    assert_eq!(told(&w, &id).len(), 1);
}

#[test]
fn where_herdr_does_not_say_what_runs_in_the_agent_s_pane_nothing_is_ended_and_it_is_asked_again() {
    let w = world_with(Opts { repo: true, settings: json!({ "limit.memory": "16g" }), ..Default::default() });
    at_work(&w, json!({ "child": true }));
    holds(&w, 3, 20);
    w.patch(|s| s["processInfoFails"] = json!(true)); look();
    assert!(killed(&w).is_empty());
    w.patch(|s| s["processInfoFails"] = json!(false)); look();
    assert_eq!(killed(&w), vec![3]);
}
