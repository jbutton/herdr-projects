//! Its own tasks queued after yours (`autopilot.afterYours`, docs/autopilot.md). With `yes`, a wake's turn may make a
//! task of its own wait for tasks of yours in its area (`add --after`, `after`, `delegate --after`). With `no`, the
//! built-in value, `after` is refused and an add that starts at once waits only for its own (add.rs); nothing looks at
//! what a `delegate --after` names. Such a task is marked with its coordinator (`pilotAfter`): it holds no slot of
//! `autopilot.tasksAtOnce` while it waits, and once its wait is over it takes one before anything starts for it
//! (`release`, asked by actions/start.rs), the first added first. Its tasks chained behind such a one are marked too,
//! however the chain came to be (`spread`): holding slots while they wait, they would keep it from ever starting. The
//! mark then goes, and it counts as any task under
//! way; your own `delegate --now`, or dropping the wait, takes it off too, as your word is not held to autopilot's limit. The
//! wait gives no right over the task waited for, and a wake may not start its task past one of yours that is not done.
use super::add::LOCK;
use super::care::{in_area, under_way_count};
use super::limits::{board_tasks, find_task};
use super::record::{co_of, count, get, key_of, task_rec, tasks, words};
use crate::after::{after_of, checked, names, refs_of, say, stand_of, Stand, Wait, STAGE};
use crate::clock::now;
use crate::coordinator::{co::Co, state::all as all_coordinators};
use crate::err::Res;
use crate::herdr::cli::same_socket;
use crate::json::*;
use crate::store::files::with_lock_wait;
use crate::store::tasks::{find, list, update, Change, ListOpts};
use std::collections::HashSet;

/// The setting.
pub const AFTER: &str = "autopilot.afterYours";
/// The mark on a task queued so: the key of the coordinator whose limit it starts under.
pub const MARK: &str = "pilotAfter";
/// How long an add of a wake that is about to start its task counts before the task itself does.
const STARTING_MS: i64 = 60_000;

pub fn allowed(co: &Co) -> bool { words(co, AFTER) == "yes" }
/// Queued after tasks of yours, or behind one that is, and not started yet: it holds no slot of its coordinator's.
pub fn queued(t: &Obj) -> bool { t.b(MARK) && [STAGE, "queued"].contains(&t.s("stage")) && !t.b("archivedAt") }
/// Its wait is over, and it waits for a slot of its coordinator's.
pub fn held(t: &Obj) -> bool { queued(t) && t.s("stage") == "queued" }
/// Its tasks queued so.
pub fn queued_of(ap: &Obj, board: &[Obj]) -> Vec<Obj> { tasks(ap).iter().filter_map(|r| board.iter().find(|t| t.s("id") == r.s("id") && queued(t))).cloned().collect() }

/// The tasks of `ids` that are not its own, and of those the ones not done.
fn not_own(ap: &Obj, ids: &[String]) -> Vec<String> { ids.iter().filter(|i| task_rec(ap, i).is_none()).cloned().collect() }
fn not_done(ap: &Obj, ids: &[String]) -> Vec<String> { not_own(ap, ids).into_iter().filter(|i| stand_of(i) != Stand::Done).collect() }
/// The tasks here that are queued so, and every one that waits for one of them, through any others.
fn behind() -> HashSet<String> {
    let all = list(ListOpts::default());
    let mut set: HashSet<String> = all.iter().filter(|t| queued(t)).map(|t| t.t("id")).collect();
    while !set.is_empty() {
        let more: Vec<String> = all.iter().filter(|t| !set.contains(t.s("id")) && after_of(t).iter().any(|i| set.contains(i))).map(|t| t.t("id")).collect();
        if more.is_empty() { break; }
        set.extend(more);
    }
    set
}
fn follows(ids: &[String]) -> bool { let b = behind(); ids.iter().any(|i| b.contains(i)) }
/// Would a task that waits for `ids` wait now for one of yours, or behind one that does, holding no slot?
pub fn waits(co: &Co, ap: &Obj, ids: &[String]) -> bool { (allowed(co) && !not_done(ap, ids).is_empty()) || follows(ids) }
/// The same for a `delegate` before it runs: with the tasks its `--after` names, else those it has.
pub fn delegate_waits(co: &Co, ap: &Obj, t: &Obj, flags: &Obj) -> bool {
    let named = flags.get("after").filter(|v| v.is_string()).map(|v| refs_of(&text(v)).iter().map(|r| find(r).map(|d| d.t("id")).unwrap_or_else(|_| r.clone())).collect());
    !flags.b("now") && waits(co, ap, &named.unwrap_or_else(|| after_of(t)))
}
/// Whose autopilot limit a task waiting for `ids` starts under, for its mark. None: the limit was looked at already.
pub fn mark(co: &Co, ap: &Obj, ids: &[String]) -> Option<String> { ((allowed(co) && !not_own(ap, ids).is_empty()) || follows(ids)).then(|| key_of(co)) }

/// Refuses, for the command `what`, a wait for a task it may not wait for: `ids` as `after::checked` gave them.
pub fn may_wait(co: &Co, ap: &Obj, what: &str, ids: &[String]) -> Res<()> {
    for id in not_own(ap, ids) {
        let why = match find_task(&id) {
            Ok(t) if !in_area(co, &t) => "is outside its area",
            Ok(t) if t.at("autopilot").is_object() => "was added by another coordinator's autopilot",
            Ok(_) => continue,
            Err(_) => "is outside its area: no open board heard its machine lately",
        };
        crate::refuse!("Refused in an autopilot wake: {what} --after {id}. A task of its own waits only for its own tasks and for the human's in its area ({AFTER} yes): {} {why}.", say(&id));
    }
    Ok(())
}
/// Why a wake may not change what `t` waits for to `next` (None: it stays), or start it `now`: one of yours that it
/// waits for is not done, and it would start without it, or no longer wait for you over one that went wrong.
fn past_yours(co: &Co, ap: &Obj, t: &Obj, next: Option<&[String]>, now: bool) -> Option<String> {
    if !allowed(co) && !t.b(MARK) { return None; }
    let cur = after_of(t);
    let mut open = not_done(ap, &cur);
    if now {
        for i in not_done(ap, next.unwrap_or(&[])) { if !open.contains(&i) { open.push(i); } }
        return (!open.is_empty()).then(|| format!("It waits for {} of the human's, not done yet: starting it before that is the human's.", names(&open)));
    }
    let next = next?;
    open.retain(|i| !next.contains(i));
    if let Some(why) = open.iter().find_map(|i| match stand_of(i) { Stand::Broken(w) => Some(w), _ => None }) { return Some(format!("It waits for the human's word: {why}, and that task is the human's.")); }
    (!open.is_empty() && next.iter().all(|i| stand_of(i) == Stand::Done)).then(|| format!("It would start before {} of the human's is done: that is the human's.", names(&open)))
}
/// A wake's `delegate`, checked: the wait as `delegate_with` takes it, with whose limit it starts under.
pub fn delegate(co: &Co, id: &str, w: Wait) -> Res<Wait> {
    let (t, ap) = (find(id)?, get(co));
    let next = match &w.after { Some(r) if allowed(co) || t.b(MARK) => Some(checked(Some(t.s("id")), r)?), _ => None };
    if let (Some(n), true) = (&next, allowed(co)) { may_wait(co, &ap, &format!("delegate {}", t.s("id")), n)?; }
    if let Some(why) = past_yours(co, &ap, &t, next.as_deref(), w.now) { crate::refuse!("Refused in an autopilot wake: delegate {}. {why}", t.s("id")); }
    let pilot = mark(co, &ap, &next.unwrap_or_else(|| after_of(&t))).or_else(|| queued(&t).then(|| t.t(MARK)));
    Ok(Wait { pilot, ..w })
}
/// A wake's `after`, checked: whose limit the task starts under. One queued under it stays so, whatever it now waits for.
pub fn change(co: &Co, id: &str, refs: &[String]) -> Res<Option<String>> {
    let (t, ap) = (find(id)?, get(co));
    let next = checked(Some(t.s("id")), refs)?;
    may_wait(co, &ap, &format!("after {}", t.s("id")), &next)?;
    if let Some(why) = past_yours(co, &ap, &t, Some(&next), false) { crate::refuse!("Refused in an autopilot wake: after {}. {why}", t.s("id")); }
    Ok(mark(co, &ap, &next).or_else(|| queued(&t).then(|| t.t(MARK))))
}

/// A coordinator's tasks that wait behind one queued so, marked as it is: also those chained before it was put after
/// yours, by you, or since the setting was turned off.
pub fn spread(socket: &str) {
    let set = behind();
    if set.is_empty() { return; }
    for co in all_coordinators(socket) {
        for id in tasks(&get(&co)).iter().map(|r| r.t("id")).filter(|i| set.contains(i)) {
            let _ = update(&id, |t| { if t.s("stage") != STAGE || t.b(MARK) { return Ok(Change::Keep); } t.put(MARK, key_of(&co)); Ok(Change::Write) });
        }
    }
}
/// Before queued tasks start (actions/start.rs): each whose wait for yours is over takes a slot of its coordinator's
/// while one is free, the first added first; the rest stay queued. Counted and taken under the lock the adds take.
pub fn release(socket: &str) {
    let mut waiting: Vec<_> = list(ListOpts::default()).into_iter().filter(|t| held(t) && same_socket(t.at("link").s("socket"), socket)).collect();
    if waiting.is_empty() { return; }
    spread(socket);
    waiting.sort_by_key(|t| (t.i("created"), t.i("n")));
    let _ = with_lock_wait(LOCK, 5000, || {
        for w in &waiting {
            let co = co_of(socket, w.s(MARK));
            let (ap, board) = (get(&co), board_tasks());
            if (under_way_count(&ap, &board) + starting(&ap, &board)) as i64 >= count(&co, "autopilot.tasksAtOnce") { continue; }
            update(w.s("id"), |t| { if !held(t) { return Ok(Change::Keep); } t.del(MARK); Ok(Change::Write) })?;
        }
        Ok(())
    });
}
/// Its adds that took a slot a moment ago and whose task is not started yet (add.rs: `starting`).
fn starting(ap: &Obj, board: &[Obj]) -> usize {
    tasks(ap).iter().filter(|r| r.b("starting") && now() - r.i("at") < STARTING_MS && board.iter().any(|t| t.s("id") == r.s("id") && t.s("stage") == "todo" && !t.b("archivedAt"))).count()
}
/// The line of `autopilot show` that names its tasks queued so, each that waits for you or for a slot with why.
pub fn shown(ap: &Obj, board: &[Obj], tag: &dyn Fn(&str) -> String) -> Option<String> {
    let all: Vec<String> = queued_of(ap, board).iter().map(|t| format!("{} ({})", tag(t.s("id")), t.so("afterBlocked").map(|w| format!("waits for the human: {w}")).unwrap_or_else(|| crate::shown::queue::words(t)))).collect();
    (!all.is_empty()).then(|| format!("Queued after the human's tasks, or behind one that is (no slot until they start): {}", all.join(", ")))
}
