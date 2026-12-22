//! What people told a task after its description (`tell`, a reply: store/said_by.rs), as the work's and the plan's
//! reviewers read it: newest last, at most `MOST` of them and `CHARS` in all, the newest kept, and all of them in a file
//! the section names when that is not everything (in_full.rs); where it differs from the details, it wins. What was told
//! before the description last changed (`describedAt`, actions/filing.rs) is behind it and left out. A task nobody told
//! anything since gets no such section.
use super::in_full;
use crate::clock::iso;
use crate::json::*;
use crate::status_words::who::YOU;
use crate::store::said_by::{told, Told};
use std::path::Path;

/// The most of them read, and how much of their words in all.
pub const MOST: usize = 10;
pub const CHARS: usize = 3000;
/// The section's first line.
pub const HEAD: &str = "Later instructions (newest last; where they differ from the details, they win):";

/// The section, or nothing when nobody told the task anything since its description last changed. What of it does not
/// fit is in a file of the review's folder `dir`, with all the rest (in_full.rs).
pub fn later(t: &Obj, dir: &Path) -> String {
    let all = told(t.s("id"));
    // Told before the description last changed: the new description already says what holds.
    let since = all.iter().position(|m| m.at >= t.i("describedAt")).unwrap_or(all.len());
    let line = |m: &Told, words: &str| format!("- {} ({}): {}", if m.by == YOU { "the human" } else { "the coordinator" }, iso(m.at), words.replace('\n', "\n  "));
    let (mut kept, mut room, mut cut) = (vec![], CHARS, false);
    for m in all[since..].iter().rev().take(MOST) {
        let n = m.text.chars().count();
        // The newest is kept, cut short if it alone is longer than the cap; an older one goes in whole or not at all.
        if n > room && !kept.is_empty() { break; }
        cut = cut || n > room;
        kept.push(line(m, &crate::text::start(&m.text, room)));
        room = room.saturating_sub(n);
    }
    if kept.is_empty() { return String::new(); }
    kept.reverse();
    let mut more = String::new();
    if cut || kept.len() < all.len() - since {
        let whole: Vec<String> = all[since..].iter().map(|m| line(m, &m.text)).collect();
        match in_full::keep(dir, "later-instructions.md", &whole.join("\n")) {
            Some(file) => more = format!("({})\n", in_full::pointer(&file, "Every instruction since the details last changed, whole,")),
            None => kept = whole,
        }
    }
    let left = all.len() - kept.len();
    let note = match left { 0 => String::new(), 1 => "(One older instruction is left out.)\n".into(), n => format!("({n} older instructions are left out.)\n") };
    format!("{HEAD}\n{note}{more}{}", kept.join("\n"))
}
