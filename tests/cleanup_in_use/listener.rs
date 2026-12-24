//! The git file watcher Claude Code keeps while it runs is its own: in a group of its own, its input wired to the agent,
//! its output and errors on `/dev/null`. It keeps no space in use and a stop keeps it. A command beside it, one another
//! agent runs so, or one under a command still does, and it ends once Claude Code is gone.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::herdr::procs::{real_wiring, running, Wiring};
use sw::json::*;

const DAY: i64 = 86_400_000;
const WRAP: &str = r#"exec 3<&0; "$@" & watcher=$!; (read -r _ <&3; kill 0) & stopper=$!; wait $watcher; kill $stopper"#;

/// The agent (1), and the watcher it started two minutes later (21), with the git (22) and the shell (23) under it.
fn table() -> Value {
    json!({
        "1": { "up": 4194400, "born": "100000", "runs": "claude" },
        "21": { "up": 1, "born": "220000", "runs": format!("/bin/sh -c {WRAP} sh git --literal-pathspecs -c core.fsmonitor= fsmonitor--daemon run"), "wired": "input" },
        "22": { "up": 21, "born": "220000", "runs": "git --literal-pathspecs -c core.fsmonitor= fsmonitor--daemon run" },
        "23": { "up": 21, "born": "220000", "runs": format!("/bin/sh -c {WRAP} sh git") },
    })
}
fn dev_server() -> Value { json!({ "up": 1, "born": "230000", "runs": "node /srv/app/dev-server.js" }) }
fn show(w: &World, t: &Obj, table: Value) {
    let pane = t.at("link").t("pane");
    w.patch(|s| {
        s["pids"] = json!(false); // the pane shows the agent as pid 1
        s["table"] = table;
        s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == pane).unwrap()["tool"] = json!(true);
    });
}
/// A task that is done and was cleaned up, or kept, with these processes in its agent's terminal.
fn done(table: Value, cleanup: bool) -> (World, Obj) {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "workspace.cleanup": cleanup }), ..Default::default() });
    if !cleanup { sw::clock::set(Some(1_800_000_000_000)); } // the archive's days are counted; a clean-up waits by the clock
    let id = to_approval(&w, "Watched");
    show(&w, &task(&id), table);
    sw::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    (w, t)
}
/// One housekeeping pass, and the clean-up it starts.
fn pass(w: &World, id: &str) {
    let _ = std::fs::remove_dir_all(sw::store::files::data_dir().join("stamps"));
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    let jobs = sw::runner::JOBS.with(|j| std::mem::take(&mut *j.borrow_mut()));
    for (_, _, extra) in jobs.iter().filter(|(job, i, _)| job == "cleanup" && i == id) { sw::land::cleanup_job(id, if extra.iter().any(|e| e == "--merged") { "merged" } else { "always" }); }
}
fn open(w: &World, t: &Obj) -> bool { w.state().arr("workspaces").iter().any(|x| x.at("workspace_id") == t.at("link").at("workspace")) }

#[test]
fn claude_codes_git_watcher_keeps_no_space_in_use() {
    let (_w, t) = done(table(), true);
    assert!(t.b("cleaned") && !t.b("kept"), "{:?}", t.at("kept"));
}

#[test]
fn a_command_beside_the_watcher_keeps_the_space_and_the_next_pass_after_it_ends_cleans_up() {
    let mut both = table();
    both["24"] = dev_server();
    let (w, t) = done(both, true);
    let id = t.s("id");
    assert!(text(&t.arr("kept")[0]).ends_with("(its space is in use beside its agent: node …/dev-server.js (pid 24) runs in a group of its own)"), "{:?}", t.at("kept"));
    pass(&w, id);
    assert!(open(&w, &t) && task(id).b("tidy"), "still in use");
    w.patch(|s| s["table"] = table());
    pass(&w, id);
    assert!(task(id).b("cleaned") && !task(id).b("kept") && !open(&w, &t), "only the watcher is left: cleaned up by itself");
}

#[test]
fn a_done_task_archives_itself_with_the_watcher_there_and_not_with_a_command_beside_it() {
    let mut both = table();
    both["24"] = dev_server();
    let (w, t) = done(both, false);
    let id = t.s("id");
    sw::store::settings::change::set_value("archive.doneAfter", &json!("1d"), &sw::store::settings::lookup::Scope::you()).unwrap();
    sw::clock::advance(DAY + 60_000);
    pass(&w, id);
    assert!(!task(id).b("archivedAt") && open(&w, &t), "the dev server keeps it");
    w.patch(|s| s["table"] = table());
    pass(&w, id);
    assert!(task(id).b("archivedAt") && !open(&w, &t), "free: archived, its space closed");
}

#[test]
fn only_what_claude_code_runs_itself_is_taken_for_it_and_a_stop_keeps_it() {
    let (w, t) = done(table(), false);
    let pane = t.at("link").t("pane");
    let api = sw::herdr::Herdr::new(None);
    let beside = |agent: &str| sw::herdr::busy::beside_agent(&api, &pane, agent, true);
    let launched = |agent: &str| sw::herdr::launched::tree(&api, &pane, agent).unwrap().launched;
    assert_eq!((beside("claude").len(), launched("claude").len()), (0, 0));
    assert_eq!((beside("codex").len(), launched("codex").len()), (1, 3), "another agent's command may look the same");
    // the same watcher with its streams elsewhere, as one started by hand or by the shell tool has them
    let mut by_hand = table();
    by_hand["21"]["wired"] = Value::Null;
    show(&w, &t, by_hand);
    assert_eq!((beside("claude").len(), launched("claude").len()), (1, 3));
    // and one that runs under a command: the command is what is in use
    let mut under = table();
    under["24"] = dev_server();
    under["21"]["up"] = json!(24);
    show(&w, &t, under);
    assert_eq!((beside("claude").len(), launched("claude").len()), (1, 4));
}

#[test]
fn real_programs_a_watcher_listens_to_its_agent_and_ends_with_it_and_a_command_does_not_listen() {
    use std::{os::{fd::OwnedFd, unix::{net::UnixStream, process::CommandExt}}, process::{Child, Command, Stdio}};
    let me = std::process::id() as i64; // the agent
    let _turn = one_at_a_time();
    let run = |i: Stdio, o: Stdio, e: Stdio| Command::new("/bin/sh").args(["-c", WRAP, "sh", "sleep", "30"]).stdin(i).stdout(o).stderr(e).process_group(0).spawn().unwrap();
    let wired = |c: &Child| real_wiring(c.id() as i64, &[me]);
    let (theirs, ours) = UnixStream::pair().unwrap();
    let mut watcher = run(OwnedFd::from(theirs).into(), Stdio::null(), Stdio::null());
    let pid = watcher.id() as i64;
    // what the shell runs, once both are there: before that it may still be starting
    let both = |c: &Child| (0..500).find_map(|_| sw::herdr::cli::kids(c.id() as i64).ok().filter(|k| k.len() == 2).or_else(|| { std::thread::sleep(std::time::Duration::from_millis(10)); None })).expect("both run");
    let under = both(&watcher);
    assert_eq!(wired(&watcher), Wiring::Listens);
    // no input of the agent's, or something said to a file: a command
    let file = std::env::temp_dir().join(format!("hp-listens-{me}.log"));
    let log = || Stdio::from(std::fs::File::create(&file).unwrap());
    let mut silent = Command::new("sleep").arg("30").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn().unwrap();
    let mut logs = run(Stdio::piped(), log(), Stdio::null());
    let mut errs = run(Stdio::piped(), Stdio::null(), log());
    both(&logs); both(&errs);
    let said = [wired(&silent), wired(&logs), wired(&errs)];
    drop(ours); // the agent is gone
    let ended = (0..500).any(|_| { let _ = watcher.try_wait(); let over = !under.iter().chain([&pid]).any(|p| running(*p)); if !over { std::thread::sleep(std::time::Duration::from_millis(10)); } over });
    for c in [&mut watcher, &mut silent, &mut logs, &mut errs] { unsafe { libc::kill(-(c.id() as i32), libc::SIGKILL); } let _ = c.wait(); }
    let _ = std::fs::remove_file(&file);
    assert_eq!(said, [Wiring::Elsewhere; 3]);
    assert!(ended, "the watcher and what it runs end with its agent");
}
