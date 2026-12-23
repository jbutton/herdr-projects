//! A task of yours that is stuck through the board's own fault: under `autopilot.answerYours yes` a wake's turn may
//! `finish` one whose row says Finishing while its agent is at rest, and `retry` one whose instructions the board could
//! not send, each kept on the task as autopilot's. With `no` both are refused and name the setting. Refused under both:
//! approve, stop, archive, settings, a retry after a real failure, a stop at a limit, a permission prompt, and a task
//! you acted on in its own tab since the board last typed there.
use super::{answer_yours, in_wake, verdict};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::{json, Value};
use sw::json::*;

const TAB: &str = "The human acted in this task's own tab since the board last typed there";
fn iso(at: i64) -> String { sw::clock::iso(at) }
/// A message sent from the box of the task's agent, as Claude Code saves it.
fn sent(at: i64, text: &str) -> Value { json!({ "type": "user", "timestamp": iso(at), "promptSource": "typed", "origin": { "kind": "human" }, "message": { "role": "user", "content": text } }) }
fn said(at: i64, text: &str) -> Value { json!({ "type": "assistant", "timestamp": iso(at), "message": { "id": format!("m{at}"), "role": "assistant", "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] } }) }
/// The saved conversation of the task's agent, a Claude Code one.
fn conversation(w: &World, id: &str, rows: &[Value]) {
    let file = w.base.join("talk.jsonl");
    std::fs::write(&file, rows.iter().map(|r| format!("{r}\n")).collect::<String>()).unwrap();
    sw::store::tasks::set(id, json!({ "agent": "claude", "transcript": file, "session": "talk" })).unwrap();
}
fn status(w: &World, id: &str, to: &str) {
    let pane = task(id).at("link").t("pane");
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!(to); } } });
}
/// A task of yours whose agent is at rest, the end of its turn missed: its row says Finishing.
fn yours_missed(w: &World) -> String {
    let id = w.add("Yours");
    w.script(json!({ "worker": [{ "status": "working" }] }));
    delegate(&id);
    settle(&id);
    status(w, &id, "idle");
    finishing(&id);
    id
}
fn finishing(id: &str) {
    let now = sw::clock::now();
    sw::store::tasks::set(id, json!({ "stage": "working", "kind": null, "msg": "", "failure": null, "unsent": null, "armedAt": now - 1000, "workedAt": now, "sent": null, "said": "Did the index." })).unwrap();
    assert_eq!(row(id).s("note"), "Finishing");
}
/// The board gave up on sending its agent the instructions, as submit/give_up.rs leaves it.
fn unsent(id: &str) {
    let mut f = json!({ "stage": "failed", "kind": null, "msg": sw::submit::NOT_STARTED, "unsent": { "text": "Use the new index.", "first": false, "at": sw::clock::now(), "typed": true } });
    for (k, v) in sw::store::failures::failure_patch(&obj(json!({ "stage": "send", "title": "The agent has not started on its instructions", "auth": false, "agentCanFix": false, "detail": "", "next": "" }))) { f[k] = v; }
    sw::store::tasks::set(id, f).unwrap();
}
fn show() -> String { ok(&["autopilot", "show", "--project", "proj"]) }

#[test]
fn a_wake_finishes_your_task_stuck_at_finishing_only_under_yes_and_the_task_keeps_it() {
    let w = pilot_world();
    let id = yours_missed(&w);
    let co = in_wake(&w, &[]);
    let r = refused(&["finish", &id]);
    assert!(r.contains("only while its row says Finishing and its agent is at rest (autopilot.answerYours yes would allow it)"), "{r}");
    assert!(!show().contains("stuck at Finishing"));
    answer_yours(&w, &co, "yes");
    assert!(show().lines().any(|l| l.starts_with("The human's tasks stuck at Finishing") && l.ends_with(&short(&id))), "{}", show());
    // at work, or waiting at a dialog: not stuck
    for to in ["working", "blocked"] {
        status(&w, &id, to);
        assert!(refused(&["finish", &id]).ends_with("its agent is at rest: herdr does not show its agent at rest."), "{to}: {}", verdict(&["finish", &id]));
    }
    assert!(!show().contains("stuck at Finishing"));
    status(&w, &id, "idle");
    assert!(ok(&["finish", &id]).contains("finishing with what its agent said last"));
    assert_eq!(task(&id).s("stage"), "checking");
    assert!(refused(&["finish", &id]).ends_with("its row does not say Finishing."));
    in_pane(&w, "");
    let d = sw::actions::finish_line::details(&id).unwrap();
    let kept: Vec<(String, String)> = d.at("sentByAutopilot").as_array().unwrap().iter().map(|e| (e.t("sent"), e.t("by"))).collect();
    assert_eq!(kept, vec![("finish".to_string(), "the proj coordinator's autopilot".to_string())]);
}

#[test]
fn a_wake_retries_your_task_whose_instructions_were_not_sent_only_under_yes_without_words_and_within_its_retries() {
    let w = pilot_world();
    let id = yours_missed(&w);
    let co = in_wake(&w, &[]);
    unsent(&id);
    let r = refused(&["retry", &id]);
    assert!(r.contains("could not send its agent the instructions (autopilot.answerYours yes would allow it)"), "{r}");
    answer_yours(&w, &co, "yes");
    assert!(show().lines().any(|l| l.starts_with("The human's tasks whose instructions the board could not send") && l.ends_with(&short(&id))), "{}", show());
    assert!(refused(&["retry", &id, "And drop the old one."]).contains("without words of your own"));
    assert!(ok(&["retry", &id]).contains("starting the agent again with the same text"));
    assert_eq!(sw::actions::finish_line::details(&id).unwrap().at("sentByAutopilot").as_array().unwrap().iter().map(|e| e.t("sent")).collect::<Vec<_>>(), vec!["retry"]);
    // not sent again: its one retry (autopilot.retries) is used, until its agent has worked in between
    minutes(1);
    unsent(&id);
    assert!(refused(&["retry", &id]).contains("Its retries of that task are used (autopilot.retries)"));
    assert!(!show().contains("could not send"));
    sw::store::tasks::set(&id, json!({ "workedAt": sw::clock::now() })).unwrap();
    assert_eq!(verdict(&["retry", &id]), "ok");
    in_pane(&w, "");
}

#[test]
fn everything_else_of_yours_stays_refused_with_the_setting_on_and_off() {
    let w = pilot_world();
    let id = yours_missed(&w);
    let co = in_wake(&w, &[]);
    let failed = |stage: &str| json!({ "stage": "failed", "msg": "Failed", "unsent": null, "failure": { "stage": stage, "title": "Failed", "detail": "x", "auth": false } });
    let states = [
        ("check failed", failed("check")), ("review failed", failed("review")), ("agent stopped", failed("agent")),
        ("stopped at a limit", json!({ "stage": "stopped", "limitStop": { "limit": "time" }, "failure": null })),
        ("stopped", json!({ "stage": "stopped", "limitStop": null })),
        ("permission prompt", json!({ "stage": "asks", "kind": "permission", "msg": "Allow it?" })),
        ("no summary", json!({ "stage": "nosummary", "kind": null })),
        ("approval", json!({ "stage": "approval", "kind": "permission" })),
    ];
    for v in ["no", "yes"] {
        answer_yours(&w, &co, v);
        for (name, rec) in &states {
            sw::store::tasks::set(&id, rec.clone()).unwrap();
            for c in ["finish", "retry"] {
                let r = verdict(&[c, &id]);
                assert!(r.starts_with(&format!("Refused in an autopilot wake: {c} {id}.")), "{v} {name} {c}: {r}");
                assert_eq!(r.contains("autopilot.answerYours yes would allow it"), v == "no", "{v} {name} {c}: {r}");
            }
        }
        // also on a task it may finish, and on one it may retry
        for stuck in [finishing as fn(&str), unsent] {
            stuck(&id);
            for a in [vec!["approve", id.as_str()], vec!["stop", id.as_str()], vec!["archive", id.as_str()], vec!["tell", id.as_str(), "Go on."], vec!["set", "review.when", "never", "--task", id.as_str()]] {
                assert!(verdict(&a).starts_with("Refused in an autopilot wake"), "{v} {a:?}: {}", verdict(&a));
            }
        }
        // the one command is not the other's: a task not sent its instructions is not finished, nor a stuck one retried
        assert!(verdict(&["finish", &id]).starts_with("Refused"));
        finishing(&id);
        assert!(verdict(&["retry", &id]).starts_with("Refused"));
    }
    // left to you, and a chat: never, whatever the setting
    sw::store::tasks::set(&id, json!({ "chatRun": true })).unwrap();
    assert!(verdict(&["finish", &id]).ends_with("It may only finish tasks it may look after."));
    sw::store::tasks::set(&id, json!({ "chatRun": false })).unwrap();
    assert_eq!(verdict(&["finish", &id]), "ok");
    sw::autopilot::record::change(&co, |ap, _| { sw::autopilot::record::own_task(ap, &id, "started", sw::clock::now()); sw::autopilot::record::with_task(ap, &id, |r| { r.put("left", true); }); true }).unwrap();
    assert!(verdict(&["finish", &id]).ends_with("It may only finish tasks it may look after."));
    in_pane(&w, "");
}

#[test]
fn a_task_you_acted_on_in_its_own_tab_since_the_board_typed_there_stays_yours() {
    let w = pilot_world();
    let id = yours_missed(&w);
    let co = in_wake(&w, &[]);
    answer_yours(&w, &co, "yes");
    minutes(1);
    let t0 = sw::clock::now();
    sw::store::said_by::note_board(&id, "Carry on with the index.");
    let (board, before) = (sent(t0 + 500, "Carry on with the index."), sent(t0 - 5000, "my own words, earlier"));
    let done = said(t0 + 2000, "Did the index.");
    minutes(1);
    // what the board typed, also inside a paste, and your words from before it: not since
    let pasted = sent(t0 + 500, "<pasted_content id=\"ab12\">\nCarry on with the index.\n</pasted_content id=\"ab12\">");
    for b in [&board, &pasted] {
        conversation(&w, &id, &[before.clone(), b.clone(), done.clone()]);
        finishing(&id);
        assert_eq!(verdict(&["finish", &id]), "ok");
    }
    // a compaction of its session, which herdr shows as work, is nothing you did
    sw::store::tasks::set(&id, json!({ "turnBy": "typed", "turnOpen": true })).unwrap();
    assert_eq!(verdict(&["finish", &id]), "ok");
    // your words in its tab, or its turn stopped by hand there
    let stop = json!({ "type": "user", "timestamp": iso(t0 + 4000), "message": { "role": "user", "content": [{ "type": "text", "text": "[Request interrupted by user]" }] } });
    for yours in [vec![sent(t0 + 3000, "leave the old one"), said(t0 + 4000, "Left it.")], vec![stop]] {
        let mut rows = vec![board.clone(), done.clone()]; rows.extend(yours);
        conversation(&w, &id, &rows);
        finishing(&id);
        assert!(refused(&["finish", &id]).contains(TAB), "{}", verdict(&["finish", &id]));
        assert!(!show().contains("stuck at Finishing"));
    }
    // the same for a retry: your words before the instructions that were not sent, then after them
    unsent(&id);
    assert_eq!(verdict(&["retry", &id]), "ok");
    conversation(&w, &id, &[board, done, sent(sw::clock::now() + 1000, "do this instead")]);
    assert!(refused(&["retry", &id]).contains(TAB));
    // no conversation to read: what herdr saw says it
    sw::store::tasks::set(&id, json!({ "transcript": null, "session": "gone", "turnBy": "typed" })).unwrap();
    assert!(refused(&["retry", &id]).contains(TAB));
    in_pane(&w, "");
}

#[test]
fn autopilot_show_says_when_your_task_at_finishing_still_waits_for_its_own_background_work() {
    let w = pilot_world();
    let id = yours_missed(&w);
    let co = in_wake(&w, &[]);
    answer_yours(&w, &co, "yes");
    let at = sw::clock::now();
    let started = json!({ "type": "user", "timestamp": iso(at), "message": { "role": "user", "content": [{ "type": "tool_result", "content": "Command running in background" }] }, "toolUseResult": { "backgroundTaskId": "b1" } });
    conversation(&w, &id, &[started, said(at + 1, "Waiting for the checks.")]);
    finishing(&id);
    assert!(show().contains(&format!("{} (something it left running in the background has not ended", short(&id))), "{}", show());
    in_pane(&w, "");
}

/// Verdicts of `finish` on a stuck task and `retry` on one not sent its instructions, with this conversation.
fn both(w: &World, id: &str, rows: &[Value]) -> [String; 2] {
    conversation(w, id, rows);
    finishing(id);
    let f = verdict(&["finish", id]);
    unsent(id);
    sw::store::tasks::set(id, json!({ "unsent": { "text": "x", "first": false, "at": 1, "typed": true } })).unwrap();
    [f, verdict(&["retry", id])]
}

#[test]
fn what_you_did_in_the_tab_is_seen_whatever_came_after_it() {
    let w = pilot_world();
    let id = yours_missed(&w);
    let co = in_wake(&w, &[]);
    answer_yours(&w, &co, "yes");
    let t0 = sw::clock::now();
    sw::store::said_by::note_board(&id, "Carry on with the index.");
    minutes(20);
    let board = sent(t0 + 500, "Carry on with the index.");
    let user = |at: i64, text: &str| json!({ "type": "user", "timestamp": iso(at), "message": { "role": "user", "content": text } });
    let output = json!({ "type": "user", "timestamp": iso(t0 + 60_000), "message": { "role": "user", "content": [{ "type": "tool_result", "content": "x".repeat(900 * 1024) }] }, "toolUseResult": { "stdout": "" } });
    let notice = user(t0 + 61_000, "<task-notification>\n<task-id>b1</task-id>\n<status>completed</status>\n</task-notification>");
    let end = said(t0 + 62_000, "Did the index.");
    // after the board's words alone, however long the turn and with a command's end in it: nothing of yours
    let rows = |yours: Option<Value>| [Some(board.clone()), yours, Some(output.clone()), Some(notice.clone()), Some(end.clone())].into_iter().flatten().collect::<Vec<Value>>();
    assert_eq!(both(&w, &id, &rows(None)), ["ok", "ok"]);
    let yours = [
        ("words", sent(t0 + 40_000, "Stop that. I take this one over.")),
        ("the board's own words again", sent(t0 + 40_000, "Carry on with the index.")),
        ("the same words long after", sent(t0 + 10 * 60_000, "Carry on with the index.")),
        ("queued words", json!({ "type": "attachment", "timestamp": iso(t0 + 40_000), "attachment": { "type": "queued_command", "commandMode": "prompt", "origin": { "kind": "human" }, "prompt": "leave it" } })),
        ("a stop", json!({ "type": "user", "timestamp": iso(t0 + 40_000), "message": { "role": "user", "content": [{ "type": "text", "text": "[Request interrupted by user]" }] } })),
        ("a stop in a tool's run", json!({ "type": "user", "timestamp": iso(t0 + 40_000), "message": { "role": "user", "content": [{ "type": "text", "text": "[Request interrupted by user for tool use]" }] } })),
        ("a shell line", user(t0 + 40_000, "<bash-input>git status</bash-input>")),
        ("a command", user(t0 + 40_000, "<command-name>/login</command-name>\n<command-message>login</command-message>\n<command-args></command-args>")),
    ];
    for (what, row) in yours {
        for r in both(&w, &id, &rows(Some(row.clone()))) { assert!(r.contains(TAB), "{what}: {r}"); }
    }
    // the board typed there again after it: its turn once more
    sw::store::said_by::note_board(&id, "Now the docs.");
    let now = sw::clock::now();
    let mut later = rows(Some(sent(t0 + 40_000, "leave it")));
    later.extend([sent(now + 500, "Now the docs."), said(now + 900, "Done.")]);
    assert_eq!(both(&w, &id, &later), ["ok", "ok"]);
    in_pane(&w, "");
}

#[test]
fn a_codex_or_pi_conversation_says_what_was_typed_and_stopped() {
    let w = world();
    let file = w.base.join("c.jsonl");
    let read = |kind: &str, rows: &[Value]| {
        std::fs::write(&file, rows.iter().map(|r| format!("{r}\n")).collect::<String>()).unwrap();
        sw::agents::acts::acts(kind, &file).map(|l| l.into_iter().map(|a| if a.stop { "stop".into() } else { a.text }).collect::<Vec<String>>())
    };
    let ev = |s: i64, p: Value| json!({ "timestamp": iso(1_800_000_000_000 + s * 1000), "type": "event_msg", "payload": p });
    let codex = [ev(1, json!({ "type": "user_message", "message": "Go" })), ev(1, json!({ "type": "item_completed", "item": { "type": "UserMessage", "content": [{ "type": "text", "text": "Go" }] } })),
        ev(9, json!({ "type": "turn_aborted", "reason": "interrupted" })), ev(20, json!({ "type": "user_message", "message": "Go" }))];
    assert_eq!(read("codex", &codex).unwrap(), ["Go", "stop", "Go"]);
    let pi = |s: i64, m: Value| json!({ "timestamp": iso(1_800_000_000_000 + s * 1000), "type": "message", "message": m });
    assert_eq!(read("pi", &[pi(1, json!({ "role": "user", "content": [{ "type": "text", "text": "Go" }] })), pi(2, json!({ "role": "assistant", "stopReason": "aborted", "content": [] }))]).unwrap(), ["Go", "stop"]);
    assert_eq!(read("hermes", &[]), None);
}
