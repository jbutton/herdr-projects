//! herdr's sidebar in its agents view (`board.sidebar agents`): unset, the config block is today's byte for byte and
//! nothing new runs; set, the block adds the waiting list's rows and cuts each space to one line, and herdr takes it.
//! Switching rewrites only the board's own block, backed up, and unset gives back the file as it was; rows of your
//! own are never touched; remove-extras still takes everything out. The waiting list says each kind of wait in the
//! board row's own words (its window, other tasks, its usage window, a free slot), soonest first, and comes and goes
//! with the queue within a tick, under the Coordinator's entry only.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use sw::actions::settings::{settings_command, Where};
use sw::flow::sidebar_entry::task_name;
use sw::flow::sidebar_spin::row_value;
use sw::flow::sidebar_waits::{line, lines, write_args, ROWS};
use sw::json::*;

fn you() -> Where { Where { task: None, repo: None, automation: None, coord: None } }
fn set(name: &str, v: &str) -> String { settings_command("set", &["set".into(), name.into()], &you(), Some(json!(v))).map(|r| r.1).unwrap_or_else(|e| e.msg) }
fn unset(name: &str) -> String { settings_command("unset", &["unset".into(), name.into()], &you(), None).map(|r| r.1).unwrap_or_else(|e| e.msg) }
fn with(base: &Obj, more: Value) -> Obj { let mut o = base.clone(); for (k, v) in more.as_object().unwrap() { o.insert(k.clone(), v.clone()); } o }
/// HERDR_CONFIG_PATH is this test's only while it runs, even when it fails.
struct ConfigPath;
impl Drop for ConfigPath { fn drop(&mut self) { unsafe { std::env::remove_var("HERDR_CONFIG_PATH") } } }
fn config_at(file: &Path) -> ConfigPath { unsafe { std::env::set_var("HERDR_CONFIG_PATH", file) }; ConfigPath }
/// The block as the board wrote it before the agents view, word for word.
fn todays_block() -> String {
    format!("# >>> herdr-projects sidebar (added by the herdr-projects plugin; `herdr-projects remove-extras` removes it)\n[ui.sidebar.agents]\nrows = [[\"state_icon\", \"machine\", \"workspace\", {{ token = \"tab\", rules = [{{ equals = \"Agent\", hide = true }}, {{ starts_with = \"Reviewer #\", hide = true }}, {{ equals = \"Coordinator\", fg = \"#89dceb\", bold = true }}, {{ contains = \" coordinator\", fg = \"#89dceb\", bold = true }}] }}], [{}, \"agent\"], [{{ token = \"$summary\", dim = true }}, \"$progress\"]]\n\n[ui.sidebar.spaces]\nrows = [[\"state_icon\", \"workspace\"], [\"branch\", \"git_status\"], [{{ token = \"$summary\", dim = true }}, \"$progress\"]]\n# <<< herdr-projects sidebar", row_value())
}
fn herdr_takes(w: &World, block: &str) {
    assert!(block.split_once('\n').unwrap().1.parse::<toml::Table>().is_ok(), "{block}");
    let file = w.base.join("herdr-check.toml");
    std::fs::write(&file, format!("{block}\n")).unwrap();
    if let Ok(o) = std::process::Command::new("herdr").args(["config", "check"]).env("HERDR_CONFIG_PATH", &file).output() {
        assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    }
}

#[test]
fn unset_or_default_the_sidebar_block_is_todays_byte_for_byte_and_agents_adds_the_waiting_rows_and_one_line_spaces() {
    let w = world();
    assert_eq!(sw::store::settings::lookup::setting("board.sidebar", None), json!("default"));
    assert_eq!(sw::extras::block_text("sidebar", ""), todays_block());
    set("board.sidebar", "default");
    assert_eq!(sw::extras::block_text("sidebar", ""), todays_block());
    set("board.sidebar", "agents");
    let b = sw::extras::block_text("sidebar", "");
    let t: toml::Table = b.split_once('\n').unwrap().1.parse().unwrap();
    let rows = |s: &str| t["ui"]["sidebar"][s]["rows"].as_array().unwrap().clone();
    let agents = rows("agents");
    assert_eq!(agents.len(), 3 + ROWS, "today's three rows, then one per waiting line: {b}");
    assert!(b.starts_with(&todays_block()[..todays_block().find("]]\n\n").unwrap()]), "today's rows first, unchanged: {b}");
    for n in 1..=ROWS { assert_eq!(agents[2 + n][0]["token"].as_str().unwrap_or(agents[2 + n][0].as_str().unwrap_or("")), format!("$wait{n}"), "{b}"); }
    assert_eq!(rows("spaces"), vec![toml::Value::Array(vec!["state_icon".into(), "workspace".into()])], "each space one line: {b}");
    herdr_takes(&w, &b);
    unset("board.sidebar");
    assert_eq!(sw::extras::block_text("sidebar", ""), todays_block(), "unset: today's again");
    drop(w);
}

#[test]
fn switching_rewrites_only_the_boards_block_backed_up_unset_gives_the_file_back_and_rows_of_your_own_are_never_touched() {
    let w = world();
    let file = w.base.join("fake").join("config.toml");
    let (head, tail) = ("onboarding = false\n\n[[keys.command]]\nkey = \"prefix+z\"\ntype = \"plugin_action\"\ncommand = \"other.thing\"\n\n", "\n\n[ui]\nmouse_capture = true\n");
    let before = format!("{head}{}{tail}", todays_block());
    std::fs::write(&file, &before).unwrap();
    let _env = config_at(&file);
    let said = set("board.sidebar", "agents");
    let now = read(&file);
    assert_eq!(now, format!("{head}{}{tail}", sw::extras::block_text("sidebar", "")), "{said}");
    assert!(now.contains("\"$wait1\"") && !now.contains(&todays_block()), "{now}");
    assert_eq!(read(&Path::new(&format!("{}.bak-herdr-projects", file.display()))), before, "the file before it kept");
    assert!(said.contains("herdr's sidebar changed") && said.contains("bak-herdr-projects"), "{said}");
    assert!(calls(&w).iter().any(|c| c.contains("reload-config")), "herdr told to reload");
    // The same value again: nothing to do, nothing said.
    let again = set("board.sidebar", "agents");
    assert!(!again.contains("changed"), "{again}");
    unset("board.sidebar");
    assert_eq!(read(&file), before, "unset: the file as it was, byte for byte");
    set("board.sidebar", "agents");
    // remove-extras still takes out everything the board wrote.
    sw::extras::remove_extras();
    let gone = read(&file);
    assert!(!gone.contains("herdr-projects") && !gone.contains("$wait") && gone.starts_with(head.trim_end()) && gone.contains("mouse_capture = true"), "{gone}");
    unset("board.sidebar");
    // Rows of your own: never touched, and you are told what to add.
    let own = "[ui.sidebar.agents]\nrows = [[\"agent\"]]\n";
    std::fs::write(&file, own).unwrap();
    let said = set("board.sidebar", "agents");
    assert_eq!(read(&file), own);
    assert!(said.contains("Your own sidebar rows") && said.contains("$wait1"), "{said}");
    unset("board.sidebar");
    assert_eq!(read(&file), own);
    // No block of the board's: nothing written, and it says why.
    std::fs::write(&file, "[ui]\nmouse_capture = true\n").unwrap();
    let said = set("board.sidebar", "agents");
    assert_eq!(read(&file), "[ui]\nmouse_capture = true\n");
    assert!(said.contains("not in"), "{said}");
    unset("board.sidebar");
}

#[test]
fn the_waiting_list_says_each_wait_in_the_rows_own_words_soonest_first_and_leaves_out_what_waits_for_you() {
    let w = world();
    let now = sw::clock::now();
    let hm = |t: i64| sw::usage::words::hm(t, now);
    let ids: Vec<String> = ["5B re-review", "5C deep review", "Window job", "Usage job", "Slot job", "Asks you", "Working one"].iter().map(|t| w.add(t)).collect();
    let r = |i: usize, more: Value| with(&task(&ids[i]), more);
    let (h1, h2) = (now + 3_600_000, now + 7_200_000);
    let rows = vec![
        r(1, json!({ "stage": sw::after::STAGE, "afterLeft": [ids[0]], "queuedAt": now - 5 })),
        r(3, json!({ "stage": "queued", "usageWait": { "agent": "claude", "resets": h2, "you": false }, "msg": sw::usage::words::start_line("claude", h2, false, "defer", "usage.extra", now) })),
        r(2, json!({ "stage": "queued", "windowWait": { "window": "nights", "opens": h1, "at": now }, "msg": sw::run_window::words::start_line(h1, now) })),
        r(4, json!({ "stage": "queued", "queuePlace": 1, "queuedAt": now - 10 })),
        r(5, json!({ "stage": "queued", "usageWait": { "agent": "claude", "resets": 0, "you": true }, "msg": "waits for you: …" })),
        r(6, json!({ "stage": "working", "state": "working" })),
    ];
    let tag = |i: usize| short(&ids[i]);
    let title = |i: usize| { let n = task_name(&task(&ids[i])); n.split_once(' ').map(|x| x.1.to_string()).unwrap_or_default() };
    assert_eq!(lines(&rows, &w.socket, now), vec![
        format!("⏳ {} slot Q#1 · {}", tag(4), title(4)),
        format!("⏳ {} starts {} · {}", tag(2), hm(h1), title(2)),
        format!("⏳ {} usage resets {} · {}", tag(3), hm(h2), title(3)),
        format!("⏳ {} after {} · {}", tag(1), tag(0), title(1)),
    ]);
    // Paused at its window's end, and stopped to wait for its usage window: they say when they carry on.
    let paused = r(2, json!({ "stage": "stopped", "limitStop": { "what": "window", "opens": h1 }, "msg": sw::run_window::words::stop_line(h1, now) }));
    assert_eq!(line(&paused), format!("⏳ {} continues {} · {}", tag(2), hm(h1), title(2)));
    // Another herdr session's: not this one's list.
    let far = with(&rows[3], json!({ "link": { "socket": "/elsewhere/herdr.sock" } }));
    assert!(lines(&[far], &w.socket, now).is_empty());
    // More than fit: the last line says how many more.
    let many: Vec<Obj> = (0..ROWS + 3).map(|n| with(&rows[3], json!({ "queuePlace": n + 1, "queuedAt": n }))).collect();
    let l = lines(&many, &w.socket, now);
    assert_eq!(l.len(), ROWS);
    assert_eq!(l[ROWS - 1], "⏳ +4 more waiting");
    // Each line one token; the tokens of no line taken off, in a write of their own.
    let (put, off) = write_args(&l[..2]);
    assert!(put.contains(&format!("wait1={}", l[0])) && put.contains(&"--ttl-ms".to_string()) && !put.iter().any(|a| a == "--clear-token"), "{put:?}");
    assert_eq!(off.iter().filter(|a| *a == "--clear-token").count(), ROWS - 2);
}

#[test]
fn the_waiting_list_comes_and_goes_with_the_queue_within_a_tick_under_the_coordinators_entry_only_and_never_while_off() {
    let w = world();
    let co = sw::coordinator::co::Co::top(&w.socket);
    sw::coordinator::state::change(&co, |c| { c.put("pane", "w9:p9"); true }).unwrap();
    w.patch(|st| { st["panes"].as_array_mut().unwrap().push(json!({ "pane_id": "w9:p9", "workspace_id": "w9", "tab_id": "w9:t1", "cwd": "/", "screen": "" })); });
    set("board.agents", "1");
    let (a, b) = (w.add("First one"), w.add("5B re-review"));
    delegate(&a); delegate(&b);
    assert_eq!(task(&b).s("stage"), "queued");
    let waits = |w: &World| w.state().arr("metadata").iter().filter(|m| m.s("pane") == "w9:p9" && m.arr("args").iter().any(|x| text(x).starts_with("wait") || text(x) == "wait1")).cloned().collect::<Vec<_>>();
    // Off (the default): no waiting token is written anywhere.
    sw::keeper::tick_once(&w.socket, false);
    assert!(!w.state().arr("metadata").iter().any(|m| m.arr("args").iter().any(|x| text(x).starts_with("wait"))), "{:?}", w.state().arr("metadata"));
    set("board.sidebar", "agents");
    sw::keeper::tick_once(&w.socket, false);
    let first = waits(&w);
    let put = first.iter().flat_map(|m| m.arr("args").iter().map(text)).collect::<Vec<_>>();
    assert!(put.iter().any(|x| x.starts_with("wait1=⏳ ") && x.contains(&short(&b)) && x.contains("slot Q#1")), "{put:?}");
    assert!(!w.state().arr("metadata").iter().any(|m| m.s("pane") != "w9:p9" && m.arr("args").iter().any(|x| text(x).starts_with("wait"))), "only on the Coordinator's pane");
    // Nothing changed: not written again.
    let n = waits(&w).len();
    sw::keeper::tick_once(&w.socket, false);
    assert_eq!(waits(&w).len(), n);
    // A slot comes free and it starts: its line goes on the next tick.
    set("board.agents", "2");
    sw::actions::start::start_queued(&w.socket);
    settle(&b);
    sw::keeper::tick_once(&w.socket, false);
    assert_ne!(task(&b).s("stage"), "queued");
    let last = waits(&w).last().cloned().unwrap();
    assert!(last.arr("args").iter().map(text).any(|x| x == "wait1") && last.arr("args").iter().map(text).any(|x| x == "--clear-token"), "{last:?}");
    // Switched off: what was written is taken off, once.
    set("board.sidebar", "default");
    let n = waits(&w).len();
    sw::keeper::tick_once(&w.socket, false);
    sw::keeper::tick_once(&w.socket, false);
    assert!(waits(&w).len() <= n + 1);
}
