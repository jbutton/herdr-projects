//! A wake that never arrived: typed in, and its program never took it (a dialog of its own was open, such as Claude
//! Code's `/usage`, which herdr reads as at rest and which swallows the words and the enter). Once it is 15 minutes old
//! and its words are nowhere in the saved conversation, it counts as never sent: its reasons wait again, it is not
//! counted, and it goes in anew after `autopilot.gap`. It is never sent twice: a program still at work may hold it yet,
//! so it is looked for again once that rests; and where the conversation cannot say (it cannot be read, or a turn ended
//! that it holds nothing of) the wake stays sent, and the record says it is not known to have arrived (`unsure`). Its
//! words left in the input box are taken out before the next wake; a box that holds anything else is left alone.
use super::half_typed::taken_back;
use super::tick::ANSWER_MS;
use crate::agents::input_box::typed;
use crate::agents::installed::said_to;
use crate::agents::read_turn::{tail_lines, when, TAIL};
use crate::agents::talk::file_of;
use crate::coordinator::co::Co;
use crate::coordinator::pump::active;
use crate::coordinator::state::{get, home, pumping};
use crate::herdr::Herdr;
use crate::json::*;
use std::path::{Path, PathBuf};

/// What the tick does with a wake typed in: judged by its turn as ever, looked at again later, taken back, or left as
/// sent though nothing says that it arrived (`answered`: its conversation cannot be read, but a turn ended since).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fate { AsEver, Later, Lost, Unsure { answered: bool } }
/// Its words in the saved conversation: there, not there (`since`: the conversation it is in now has something else,
/// written after they were typed),
/// or nothing to read.
enum Found { There, Not { since: bool }, Unknown }

/// `look`: what herdr says of its pane (at rest, the turns it finished, in a turn); None: no agent there, or no answer.
pub fn fate(co: &Co, c: &Obj, look: &Option<(bool, Value, bool)>, now: i64) -> Fate {
    let (w, t, mark) = (c.at("autopilot").at("wake"), c.at("autopilot").at("turn"), c.at("mark"));
    if !w.b("typedAt") || w.s("id") != t.s("id") { return Fate::AsEver; }
    let old = now - w.i("typedAt") >= ANSWER_MS;
    let rests = look.as_ref().is_some_and(|l| l.0);
    let ran = look.as_ref().is_some_and(|(rest, seq, _)| *rest && !seq.is_null() && mark.i("run") == c.i("startedAt") && seq != mark.at("seq"));
    if !old && !ran { return Fate::AsEver; }
    match found(co, c, t) {
        Found::There => Fate::AsEver,
        Found::Unknown => Fate::Unsure { answered: ran },
        Found::Not { .. } if !old || pumping(c) || c.b("typed") || !(rests || gone(co, c)) => Fate::Later,
        Found::Not { since } => if ran && !since { Fate::Unsure { answered: false } } else { Fate::Lost },
    }
}
/// herdr answers, and names no agent in its pane: its program has ended.
fn gone(co: &Co, c: &Obj) -> bool { !c.b("pane") || matches!(Herdr::new(Some(co.socket.clone())).agent_get(c.s("pane")), Ok(None)) }
/// Looked for in its conversation, in the one it may have gone on in since (`/clear` begins another), and in every other
/// of the same folder written since the wake was queued. Those others may be your own chats (a project coordinator works
/// in the repo's folder): they can show that it arrived, never that its own conversation is up to date.
fn found(co: &Co, c: &Obj, t: &Value) -> Found {
    if t.b("checked") { return Found::There; }
    let (kind, cwd, queued) = (c.at("run").s("kind"), home(co), t.i("queuedAt"));
    let Some(own) = file_of(kind, c.so("transcript").map(Path::new), c.s("session"), &cwd) else { return Found::Unknown };
    let current = active(co, c).and_then(|s| file_of(kind, None, &s, &cwd)).unwrap_or_else(|| own.clone());
    let mut files = vec![own.clone(), current.clone()];
    files.extend(beside(&own, queued));
    files.sort(); files.dedup();
    let said: Vec<Option<bool>> = files.iter().map(|f| said_to(kind, Some(f), "", &cwd, t.s("text"), queued)).collect();
    if said.contains(&Some(true)) { return Found::There; }
    if said.contains(&None) { return Found::Unknown; }
    let typed_at = t.i("typedAt");
    Found::Not { since: tail_lines(&current, TAIL).is_ok_and(|rows| rows.iter().any(|e| when(e.at("timestamp")) >= typed_at)) }
}
fn beside(own: &Path, since: i64) -> Vec<PathBuf> {
    let late = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).is_some_and(|d| d.as_millis() as i64 >= since);
    let Some(Ok(all)) = own.parent().map(std::fs::read_dir) else { return vec![] };
    all.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension() == own.extension() && late(p)).collect()
}
/// The wake counts as never sent. The gap runs from now, also for the wake of turning on (`failedAt`), and a turn that
/// ends later is not taken for the one it started.
pub fn never_sent(ap: &mut Obj, c: &Obj, now: i64) {
    let words = ap.at("turn").at("typed").clone();
    taken_back(ap);
    ap.put("lost", words); ap.put("gapFrom", now); ap.put("failedAt", now); ap.put("seenId", c.t("typedId"));
}
/// The words of a lost wake out of the input box, where they are all it holds: with one word of yours beside them,
/// nothing is touched, and the next wake waits as it does for any words of yours. One backspace for each letter: it
/// takes out no more than was typed in, and Claude Code's ctrl+u clears only one line of a wrapped text.
pub fn clear_box(co: &Co, api: &Herdr, pane: &str) {
    let lost = get(co).map(|c| c.at("autopilot").t("lost")).unwrap_or_default();
    let flat = |s: &str| s.chars().filter(|x| !x.is_whitespace()).collect::<String>();
    if flat(&lost).is_empty() || pane.is_empty() { return; }
    if api.pane_shown(pane).is_ok_and(|s| flat(&typed(&s)) == flat(&lost)) { let _ = api.agent_keys(pane, &vec!["backspace"; lost.chars().count()]); }
}
