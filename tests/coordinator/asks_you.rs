//! What the Coordinator asks you is on its pane in herdr's sidebar as a task's question is: `asks you`, with the first
//! line of the question under it. It goes when you answer, and a message that only reports never shows it.
use super::{coord_world, drain};
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

/// What its pane says now.
fn pane(w: &World) -> String {
    let _ = std::fs::remove_file(sw::store::marks::stamp_file("coordinator-sidebar-default"));
    sw::coordinator::sidebar::tell_sidebar(&w.socket);
    w.state().arr("metadata").iter().map(|m| m.arr("args").iter().map(text).collect::<Vec<_>>().join(" ")).filter(|a| a.contains("--display-agent")).last().unwrap_or_default()
}
fn tell(w: &World, words: &str) { sw::coordinator::requests::send(&w.root, words, false, "", &w.socket).unwrap(); drain(); }

#[test]
fn its_question_shows_on_its_pane_until_you_answer_and_a_report_never_does() {
    let w = coord_world();
    w.script(json!({ "coordinator": [{ "said": "Two tasks finished.\nBoth are merged." }, { "said": "🔴 `decision` **Post the 5 replies?**\n\nDraft 1: Thanks, merged." }, { "said": "Posted all five." }] }));
    tell(&w, "how is it going?");
    let p = pane(&w);
    assert!(p.contains("--display-agent Coordinator · idle --title") && p.contains("summary=Two tasks finished. Both are merged."), "{p}");
    tell(&w, "and the replies?");
    let p = pane(&w);
    assert!(p.contains("--display-agent Coordinator · asks you --title Coordinator ") && p.contains("--token summary=Post the 5 replies? "), "{p}");
    // answered: gone while it works on your answer, and after a turn that only reports
    let status = |st: &str| w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.at("agent").is_object() { p["agent"]["status"] = json!(st); } } });
    status("working");
    assert!(pane(&w).contains("--display-agent Coordinator · working --title"), "{}", pane(&w));
    status("idle");
    tell(&w, "yes, post them");
    let p = pane(&w);
    assert!(p.contains("--display-agent Coordinator · idle --title") && p.contains("summary=Posted all five."), "{p}");
}
