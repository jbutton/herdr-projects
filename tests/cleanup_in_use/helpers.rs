//! What an agent's own program starts with itself (its runtime helpers, its MCP servers) belongs to it: a stop keeps
//! it, it keeps no space in use, and it is ended once the agent is gone. A program started later is not the agent's,
//! an id given to another process since is not touched, and Codex's app server, which every Codex shares, is ended only
//! when no other Codex runs.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::{archive, finish_line};
use sw::json::*;

/// A task that waits for its approval, whose agent (pid 1) has this made process table under it.
fn with_table(w: &World, table: Value) -> String {
    let id = to_approval(w, "Helpers");
    let pane = task(&id).at("link").t("pane");
    w.patch(|s| {
        s["pids"] = json!(false); // the pane shows the agent as pid 1
        s["table"] = table;
        s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == pane).unwrap()["tool"] = json!(true);
    });
    id
}
fn table() -> Value {
    json!({
        "1": { "up": 4194400, "born": "100000", "runs": "codex" },
        "11": { "up": 1, "born": "103000", "runs": "/opt/node_repl" },
        "12": { "up": 1, "born": "103000", "runs": "/opt/uv tool uvx mcp-atlassian" },
        "13": { "up": 12, "born": "104000", "runs": "/opt/python /opt/mcp-atlassian" },
        "14": { "up": 1, "born": "190000", "runs": "node /srv/app/dev-server.js" },
    })
}
fn board() -> World { world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() }) }
fn killed(w: &World) -> Vec<i64> { let mut v: Vec<i64> = w.state().arr("killed").iter().filter_map(|v| v.as_i64()).collect(); v.sort(); v }

#[test]
fn an_archive_ends_the_helpers_started_with_the_agent_and_not_a_server_started_later() {
    let w = board();
    let id = with_table(&w, table());
    let a = archive::archive(&id).unwrap();
    assert_eq!(killed(&w), vec![11, 12, 13], "{}", a.s("msg"));
}

#[test]
fn a_stop_keeps_them_with_the_agent_and_ends_the_server_started_later() {
    let w = board();
    let id = with_table(&w, table());
    let t = task(&id);
    let e = sw::actions::stop_ends::end_launched(&t, Some("codex"));
    assert_eq!((killed(&w), e.said()), (vec![14], "Ended what it started: node …/dev-server.js (pid 14).".into()));
}

#[test]
fn a_clean_up_is_not_held_by_them_and_ends_them_after_the_agent() {
    let w = board();
    let mut t = table();
    t.as_object_mut().unwrap().remove("14");
    let id = with_table(&w, t);
    finish_line::approve(&id, None, false).unwrap();
    let c = settle(&id);
    assert!(c.s("stage") == "done" && !c.b("kept") && !c.b("stillRunning"), "{} {:?}", c.s("msg"), c.at("kept"));
    assert_eq!(killed(&w), vec![11, 12, 13], "{}", c.s("msg"));
}

#[test]
fn an_id_given_to_another_process_since_is_not_touched() {
    let w = board();
    let id = with_table(&w, table());
    let fake = w.fake.clone();
    w.during("workspace close", move || { fake.st.borrow_mut()["table"]["11"] = json!({ "up": 4194400, "born": "200000", "runs": "vim notes" }); });
    archive::archive(&id).unwrap();
    assert_eq!(killed(&w), vec![12, 13], "11 is another process by now");
}

/// The agent started the app server every Codex shares (21, 22), under which another Codex's MCP server runs too (23).
fn shared_table() -> Value {
    let mut t = table();
    let server = "/home/me/.codex/packages/app-server-daemon/current/bin/codex app-server";
    t["21"] = json!({ "up": 1, "born": "103000", "runs": format!("{server} --listen unix:// --managed-daemon") });
    t["22"] = json!({ "up": 1, "born": "103000", "runs": format!("{server} daemon pid-update-loop") });
    t["23"] = json!({ "up": 21, "born": "104000", "runs": "/opt/other-agents-mcp" });
    t
}

#[test]
fn codex_s_shared_app_server_is_ended_with_the_last_codex_only() {
    let w = board();
    let id = with_table(&w, shared_table());
    w.patch(|s| s["others"] = json!({ "codex": [5001] })); // another Codex runs, and works through it
    let e = sw::actions::stop_ends::end_launched(&task(&id), Some("codex"));
    assert_eq!((killed(&w), e.left.len()), (vec![14], 0), "a stop leaves it, and what runs under it");
    let a = archive::archive(&id).unwrap();
    assert_eq!(killed(&w), vec![11, 12, 13, 14], "{}", a.s("msg"));
    assert!(!a.s("msg").contains("Still running"), "nor is it named for you to end: {}", a.s("msg"));
    drop(w);
    let w = board();
    let mut t = shared_table();
    t["31"] = json!({ "up": 4194400, "born": "50000", "runs": "/Applications/An.app/codex app-server --listen stdio://" });
    t["32"] = json!({ "up": 4194400, "born": "50000", "runs": "/Applications/An.app/codex exec-server --remote https://example.com" });
    let id = with_table(&w, t);
    w.patch(|s| s["others"] = json!({ "codex": [21, 22, 31, 32] })); // the shared one itself, and an app's own servers
    archive::archive(&id).unwrap();
    assert_eq!(killed(&w), vec![11, 12, 13, 21, 22], "no other Codex runs: it goes too");
}

/// A real process in the task's worktree that left the one that started it, as Codex's helpers do once it is gone.
fn left_in(dir: &str) -> i32 {
    let o = std::process::Command::new("sh").args(["-c", "sleep 60 </dev/null >/dev/null 2>&1 & echo $!"]).current_dir(dir).output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().parse().unwrap()
}

#[test]
fn once_the_agent_is_gone_what_began_while_its_program_started_is_ended_and_a_later_server_is_named() {
    for (after_ms, helper) in [(1000, true), (-5000, false)] {
        let w = board();
        let id = to_approval(&w, "Gone");
        let pid = left_in(task(&id).s("worktree"));
        let ready = sw::herdr::with_agent::began(pid as i64).unwrap() + after_ms; // its program was ready after it began, or before
        sw::store::tasks::update(&id, |t| { t.put("startedAgentAt", ready); Ok(sw::store::tasks::Change::Write) }).unwrap();
        let pane = task(&id).at("link").t("pane");
        w.patch(|s| s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == pane).unwrap()["agent"] = Value::Null);
        let a = archive::archive(&id).unwrap();
        let runs = sw::herdr::procs::running(pid as i64);
        unsafe { libc::kill(pid, libc::SIGKILL) };
        assert_eq!((runs, a.s("msg").contains(&format!("(pid {pid})"))), (!helper, !helper), "{}", a.s("msg"));
    }
}

#[test]
fn a_program_of_yours_in_a_pane_without_an_agent_is_not_taken_for_one() {
    let w = board();
    let id = with_table(&w, table());
    let pane = task(&id).at("link").t("pane");
    let tree = |agent: &str| sw::herdr::launched::tree(&sw::herdr::Herdr::new(None), &pane, agent).unwrap();
    assert_eq!((tree("codex").agent, tree("codex").with.len()), (vec![1], 3));
    assert!(tree("").agent.is_empty() && tree("").with.is_empty(), "what it runs is yours");
}
