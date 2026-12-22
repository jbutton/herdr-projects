//! A command a Codex agent left running is its own work still going: a turn that ends while one runs is not the end of
//! the task's work or of a review. Its end is written to the conversation but starts no turn, so the board looks again
//! by itself; an end that was never written holds nothing once the agent has no such process.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use sw::agents::codex_commands::left;
use sw::json::*;

fn codex_home() -> PathBuf { PathBuf::from(std::env::var("CODEX_HOME").unwrap()).join("sessions").join("2026") }
fn lines_of(lines: &[Value]) -> String { lines.iter().map(|l| format!("{l}\n")).collect() }
/// One call's output, as Codex 0.173.0 writes it for a script: what it printed, each a text of its own.
fn output(at: &str, texts: &[&str]) -> Value {
    let all: Vec<Value> = std::iter::once(&"Script completed\nWall time 1.2 seconds\nOutput:\n").chain(texts).map(|t| json!({ "type": "input_text", "text": t })).collect();
    json!({ "timestamp": at, "type": "response_item", "payload": { "type": "custom_tool_call_output", "call_id": "call_x", "output": all } })
}
fn running(id: i64) -> String { json!({ "chunk_id": "e7703b", "wall_time_seconds": 1.0005, "session_id": id, "original_token_count": 0, "output": "" }).to_string() }
fn exited() -> String { json!({ "chunk_id": "0a9515", "wall_time_seconds": 0.8, "exit_code": 0, "original_token_count": 3, "output": "ok\n" }).to_string() }
/// A command's end, as Codex writes it: also after the turn has ended.
fn ended(at: &str, id: i64, printed: &str) -> Value {
    json!({ "timestamp": at, "type": "event_msg", "payload": { "type": "item_completed", "item": { "type": "CommandExecution", "id": "exec-x", "process_id": id.to_string(), "command": ["/bin/zsh", "-lc", "npm test"], "source": "unified_exec_startup", "status": "completed", "aggregated_output": printed, "exit_code": 0 } } })
}
/// The process the agent keeps running in a group of its own: a command (`tool`), or its MCP server (`helper`).
fn process(w: &World, t: &Obj, what: &str) {
    let pane = t.at("link").t("pane");
    w.patch(|st| for p in st["panes"].as_array_mut().unwrap().iter_mut().filter(|p| p.s("pane_id") == pane) {
        for k in ["tool", "helper"] { p[k] = json!(k == what); }
    });
}
fn reviewer_starts(w: &World) -> usize { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).count() }
fn look_again(w: &World, id: &str) -> Obj {
    sw::clock::advance(sw::finish::helpers_due::LOOK_MS + 1000);
    sw::keeper::tick_once(&w.socket, false);
    settle(id)
}
/// A board whose fake herdr shows the processes under the agent (`process`).
fn codex_world(settings: Value) -> World { let w = cut_world("30", settings); w.patch(|st| st["pids"] = json!(false)); w }
/// A Codex worker that committed, then ended its turn with a command left running.
fn left_running(w: &World) -> (String, Obj) {
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1.", "ends": "codex-command-running-made", "leaves": "tool", "hook": true }] }));
    let id = w.add("Check left running");
    delegate(&id);
    let t = settle(&id);
    (id, t)
}

#[test]
fn a_codex_command_is_left_running_until_its_end_is_written() {
    let _w = world();
    let t0 = sw::clock::now();
    let at = |ms: i64| sw::clock::iso(t0 + ms);
    let file = codex_home().join("rollout-2026-commands.jsonl");
    std::fs::create_dir_all(codex_home()).unwrap();
    let ids = |lines: &[Value]| { std::fs::write(&file, lines_of(lines)).unwrap(); left(&file, t0) };
    // One left running, then looked at again while it runs, then ended.
    let mut lines = vec![output(&at(1000), &[&running(78434)])];
    assert_eq!(ids(&lines), ["78434"]);
    lines.push(output(&at(2000), &[&running(78434)]));
    assert_eq!(ids(&lines), ["78434"]);
    lines.push(ended(&at(3000), 78434, "ok\n"));
    lines.push(output(&at(3001), &[&exited()]));
    assert_eq!(ids(&lines), [""; 0]);
    // Several in one call: each a text of its own, a list, named by the script, or a line of a text that was cut.
    let list = json!([{ "status": "fulfilled", "value": serde_json::from_str::<Value>(&running(3)).unwrap() }]).to_string();
    let named = json!({ "tests": serde_json::from_str::<Value>(&running(4)).unwrap() }).to_string();
    let cut = format!("Warning: truncated output (original token count: 10308)\nTotal output lines: 2\n\n{}\n{}", running(5), exited());
    lines.push(output(&at(4000), &[&running(1), &exited(), &running(2), &list, &named, &cut]));
    lines.push(ended(&at(5000), 2, ""));
    assert_eq!(ids(&lines), ["1", "3", "4", "5"]);
    // A script that waited on something else prints a result after its command's end was written.
    assert_eq!(ids(&[ended(&at(1000), 7, ""), output(&at(2000), &[&running(7)])]), [""; 0]);
    // A result that has the number and the exit code is an end.
    let both = json!({ "chunk_id": "a", "wall_time_seconds": 1, "session_id": 8, "exit_code": 1, "output": "" }).to_string();
    assert_eq!(ids(&[output(&at(1000), &[&running(8)]), output(&at(2000), &[&both])]), [""; 0]);
    // Without scripts the result is plain text, the command's own output below it.
    let plain = |text: &str| json!({ "timestamp": at(1000), "type": "response_item", "payload": { "type": "function_call_output", "call_id": "call_x", "output": text } });
    assert_eq!(ids(&[plain("Chunk ID: a\nWall time: 1.0 seconds\nProcess running with session ID 9\nOutput:\n")]), ["9"]);
    assert_eq!(ids(&[plain("Chunk ID: a\nWall time: 1.0 seconds\nProcess exited with code 0\nOutput:\nProcess running with session ID 9\n")]), [""; 0]);
    // Left running by the program before this one: gone with it.
    std::fs::write(&file, lines_of(&[output(&at(1000), &[&running(78434)])])).unwrap();
    assert_eq!(left(&file, t0 + 2000), [""; 0]);
}

#[test]
fn an_id_in_what_a_command_printed_is_no_command() {
    let _w = world();
    let t0 = sw::clock::now();
    let at = sw::clock::iso(t0 + 1000);
    let file = codex_home().join("rollout-2026-printed.jsonl");
    std::fs::create_dir_all(codex_home()).unwrap();
    let ids = |lines: &[Value]| { std::fs::write(&file, lines_of(lines)).unwrap(); left(&file, t0) };
    // An id of something else, in words or as JSON.
    assert_eq!(ids(&[output(&at, &["session_id: 78434", "{\"session_id\":78434}", "{\"session_id\":78434,\"output\":\"\"}"])]), [""; 0]);
    // A result's own copy, printed by a command that has ended (a log it read), alone or among other lines.
    let log = format!("a line\n{}\n", running(78434));
    assert_eq!(ids(&[ended(&at, 11, &log), output(&at, &[&log])]), [""; 0]);
    assert_eq!(ids(&[ended(&at, 11, &running(78434)), output(&at, &[&running(78434)])]), [""; 0]);
    // Quoted in the output field of a result.
    let quoting = json!({ "chunk_id": "b", "wall_time_seconds": 1, "exit_code": 0, "output": running(78434) }).to_string();
    assert_eq!(ids(&[output(&at, &[&quoting])]), [""; 0]);
}

#[test]
fn a_codex_worker_whose_command_still_runs_is_finished_once_it_ends() {
    let w = codex_world(json!({ "worker.agent": "codex" }));
    let (id, t) = left_running(&w);
    assert_eq!((t.s("stage"), reviewer_starts(&w)), ("working", 0), "{}", t.s("msg"));
    // It is looked for again and again while it runs, and starts nothing.
    for _ in 0..3 { let t = look_again(&w, &id); assert_eq!((t.s("stage"), reviewer_starts(&w)), ("working", 0), "{}", t.s("msg")); assert!(t.b("helpersDue")); }
    // It ends: Codex writes so and says nothing more. Its MCP server runs on.
    let file = sw::agents::adapter::transcript("codex", t.s("session"), &w.root).unwrap();
    let said = format!("{}{}", read(&file), lines_of(&[ended(&sw::clock::iso(sw::clock::now()), 78434, "ok\n")]));
    std::fs::write(&file, said).unwrap();
    process(&w, &t, "helper");
    let t = look_again(&w, &id);
    assert_eq!((t.s("stage"), reviewer_starts(&w)), ("approval", 1), "{} {}", t.s("msg"), t.at("failure"));
    assert!(!t.b("helpersDue"));
}

#[test]
fn a_command_whose_process_is_gone_holds_nothing_though_its_end_was_never_written() {
    let w = codex_world(json!({ "worker.agent": "codex" }));
    let (id, t) = left_running(&w);
    assert_eq!(t.s("stage"), "working", "{}", t.s("msg"));
    process(&w, &t, "helper"); // only its MCP server is left
    let t = look_again(&w, &id);
    assert_eq!((t.s("stage"), reviewer_starts(&w)), ("approval", 1), "{} {}", t.s("msg"), t.at("failure"));
}

#[test]
fn a_codex_reviewer_whose_command_still_runs_is_waited_for() {
    let w = codex_world(json!({ "reviewer.agent": "codex" }));
    let back = json!({ "verdict": { "meets": true, "findings": [], "text": "Looks right." }, "ends": "codex-finished-made", "hook": true });
    w.script(json!({ "worker": [step(1)], "reviewer": [{ "ends": "codex-command-running-made", "leaves": "tool", "hook": true, "then": back }] }));
    let id = w.add("Reviewed beside its tests");
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), reviewer_starts(&w)), ("approval", 1), "{} {}", t.s("msg"), t.at("failure"));
}
