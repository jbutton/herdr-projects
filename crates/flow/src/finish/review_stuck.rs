//! A reviewer that never starts, or stands still before its first work: its screen is empty for 90 seconds, or says the
//! same words for 5 minutes (a spinner, a timer or a token count that moves is no new word). It is ended, started once
//! more, and then `reviewer.fallback` reviews (review.rs). Only until its saved turn shows work: from then on
//! `review.timeout` alone limits it. One that shows a dialog waits for you, and is never ended for it.
use super::review_fallback::Cut;
use crate::agents::read_turn::Turn;
use crate::herdr::Herdr;
use crate::watcher::pace::{last_lines, words_of};

/// An empty screen for this long: its program never started.
pub const EMPTY_MS: i64 = 90_000;
/// The same words for this long: it stands still.
pub const STILL_MS: i64 = 5 * 60_000;
/// Its screen is read this often.
const LOOK_MS: i64 = 5000;
/// Nobody looked for longer than this (the machine slept, herdr was down): the count starts again.
const GAP_MS: i64 = 60_000;
const AGAIN: &str = "The reviewer was started again: its ";

/// What the looks at one reviewer's screen saw. `seen`: the last look; `since`: when its words last changed; `filled`:
/// when it last showed anything; `told`: a look since its brief went in; `moved`: its words changed after such a look.
#[derive(Default)]
pub struct Watch { words: String, seen: i64, since: i64, filled: i64, told: bool, moved: bool, over: bool }
impl Watch {
    /// One pass of the waiting loop: why the reviewer is stuck, or None. `sent`: its brief went in. `works`: does its
    /// saved turn show work? None: the board does not read this program's conversations, so new words on its screen
    /// after the brief stand for it. Asked only when the screen says it is stuck.
    pub fn look(&mut self, api: &Herdr, pane: &str, now: i64, dialog: bool, sent: bool, works: impl FnOnce() -> Option<bool>) -> Option<&'static str> {
        if self.over { return None; }
        if dialog { self.seen = 0; return None; }
        if self.seen > 0 && now - self.seen < LOOK_MS { return None; }
        // Never a deep read: it would scroll its view. No agent there yet: its terminal's own screen.
        let screen = api.agent_read(pane, "visible", None).or_else(|_| api.pane_read(pane, "visible", None)).ok()?;
        let why = self.saw(&screen, now, sent)?;
        self.over = works().unwrap_or(self.moved);
        (!self.over).then_some(why)
    }
    fn saw(&mut self, screen: &str, now: i64, sent: bool) -> Option<&'static str> {
        let words = words_of(&last_lines(screen));
        let first = self.seen == 0 || now - self.seen > GAP_MS;
        let changed = words != self.words;
        if first || changed { self.since = now; }
        if first || !screen.trim().is_empty() { self.filled = now; }
        self.moved |= changed && self.told;
        self.told |= sent;
        self.seen = now;
        self.words = words;
        if now - self.filled >= EMPTY_MS { Some("screen stayed empty for 90 seconds") } else if now - self.since >= STILL_MS { Some("screen stood still for 5 minutes") } else { None }
    }
}
/// Does this end of its saved conversation show work: a word or a tokens' count of its own, a finished turn or an error?
pub fn shows_work(t: &Turn) -> bool { t.finished || !t.error.is_empty() || !t.said.is_empty() || t.usage.is_some() }
/// What the review ends with: no verdict and no round, as for one its provider cut off.
pub fn cut(why: &str) -> Cut { Cut { passing: true, reason: why.into(), error: format!("the reviewer's {why}, also when started again") } }
/// The task's line while the second one reviews, and whether a line is that one: the new start keeps it.
pub fn again(why: &str) -> String { format!("{AGAIN}{why}") }
pub fn is_again(msg: &str) -> bool { msg.starts_with(AGAIN) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_gap_in_the_looks_starts_the_count_again() {
        let mut w = Watch::default();
        assert_eq!(w.saw("", 1000, false), None);
        assert_eq!(w.saw("", 3_600_000, false), None); // the machine slept
        assert_eq!(w.saw("", 3_640_000, false), None);
        assert_eq!(w.saw("", 3_690_000, false), Some("screen stayed empty for 90 seconds"));
    }
    #[test]
    fn a_prompt_alone_is_no_work() {
        assert!(!shows_work(&Turn { pending: true, id: "u1".into(), model: "m".into(), ..Default::default() }));
        assert!(shows_work(&Turn { pending: true, said: "Reading the diff.".into(), ..Default::default() }));
    }
}
