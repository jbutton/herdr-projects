//! One task first on an old reading (docs/extra-usage.md): a reading that says a program's window is used up and is over
//! 12 hours old says nothing of now (store/usage.rs: `Now::old`). One task held back for it goes on, and its first answer
//! gives the new reading; the others wait for that. One that ends, stops or waits with nothing read lets the next go.
use super::words::setting_for;
use crate::json::*;
use crate::store::tasks::get;
use crate::store::usage::{first, now_of, take_first};

/// How long a task just let go may take until its stage says it runs.
const GRACE: i64 = 60_000;
/// The stages in which its program may still answer.
const RUNS: [&str; 5] = ["starting", "setup", "working", "checking", "reviewing"];

/// Is no other task than `id` ahead, as the record's `first` says?
fn free_of(f: &Value, id: &str, at: i64) -> bool {
    if !f.b("id") || f.s("id") == id { return true; }
    !(0..GRACE).contains(&(at - f.i("at"))) && !get(f.s("id")).is_some_and(|t| RUNS.contains(&t.s("stage")) && !t.b("archivedAt"))
}
/// Could this task go first on the program's old reading now? Only asked: nothing is kept.
pub fn free(kind: &str, id: &str, at: i64) -> bool { free_of(&first(kind), id, at) }
/// May this task go on, as far as the age of the reading says? On an old one it is the first from here on, or waits.
pub fn goes(kind: &str, id: &str, at: i64) -> bool { !now_of(kind, at).old || take_first(kind, id, at, |f| free_of(f, id, at)) }
/// The same for a stopped task about to carry on by itself. One not stopped for extra usage, or whose program may run on
/// it (`allow`), waits for no reading.
pub fn lets_go(t: &Obj, at: i64) -> bool {
    let ls = t.at("limitStop");
    ls.s("what") != "usage" || setting_for(t, ls.s("limit")) == "allow" || goes(ls.s("limit"), t.s("id"), at)
}
/// You started it yourself: it is the first, whoever was.
pub fn put_first(kind: &str, id: &str, at: i64) { if now_of(kind, at).old { take_first(kind, id, at, |_| true); } }
