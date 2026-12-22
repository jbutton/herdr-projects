//! Who runs under whom, read from the system in one go (no program is started for it), and which process a process id
//! means: its id with the moment it began. The system gives an id away again once its process ended, so what is to be
//! ended is asked again, right before each signal, whether it is still the same process.
use std::collections::HashMap;

/// One process as it was seen: its id, the one it runs under, and when it began, in the system's own count.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Proc { pub pid: i32, pub up: i32, pub born: String }

/// The process that has this id now, where the system tells (this user's own; a test's stand-in tells of its own).
pub fn seen(pid: i32) -> Option<Proc> {
    if let Some(f) = crate::herdr::cli::fake().filter(|f| f.stands_for(pid as i64)) { return Some(Proc { pid, up: 0, born: f.born(pid as i64) }); }
    real(pid)
}
#[cfg(target_os = "macos")]
fn real(pid: i32) -> Option<Proc> { super::mac::began(pid).map(|(up, born)| Proc { pid, up, born }) }
#[cfg(not(target_os = "macos"))]
fn real(pid: i32) -> Option<Proc> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest: Vec<&str> = s[s.rfind(')')? + 2..].split(' ').collect();
    Some(Proc { pid, up: rest.get(1)?.parse().ok()?, born: rest.get(19)?.to_string() })
}
/// Does this id still mean the process that was seen, and does it run?
pub fn still(p: &Proc) -> bool { !super::ended(p.pid) && seen(p.pid).is_some_and(|n| n.born == p.born) }

/// Was it left behind: has the one that started it, or started the first of `ours` above it, ended? The system then runs
/// it under its first process, or (Linux) under your session's own.
pub fn left_behind(pid: i32, ours: &[i32]) -> bool {
    let line = super::line_of(pid);
    match line.iter().find(|p| !ours.contains(p)) { None => true, Some(up) => takes_in(*up) }
}
#[cfg(target_os = "macos")]
fn takes_in(_pid: i32) -> bool { false } // only the first process does, and a line ends below it
#[cfg(not(target_os = "macos"))]
fn takes_in(pid: i32) -> bool { std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| ["systemd", "init"].contains(&c.trim())) }

/// This user's processes at one moment.
pub struct Family { by: HashMap<i32, Vec<Proc>> }
impl Family {
    pub fn now() -> Family {
        let mut by: HashMap<i32, Vec<Proc>> = HashMap::new();
        for p in super::mine().into_iter().filter_map(real) { by.entry(p.up).or_default().push(p); }
        Family { by }
    }
    /// What runs right under a process.
    pub fn kids(&self, pid: i32) -> Vec<Proc> {
        if let Some(f) = crate::herdr::cli::fake().filter(|f| f.stands_for(pid as i64)) { return f.kids(pid as i64).into_iter().filter_map(|k| seen(k as i32)).collect(); }
        self.by.get(&pid).cloned().unwrap_or_default()
    }
    /// Everything below a process; what `skip` names is left out with all below it.
    pub fn below(&self, pid: i32, skip: &dyn Fn(i32) -> bool) -> Vec<Proc> {
        let (mut out, mut todo) = (Vec::<Proc>::new(), vec![pid]);
        while let Some(p) = todo.pop() {
            for k in self.kids(p) {
                if k.pid == pid || out.contains(&k) || skip(k.pid) { continue; }
                todo.push(k.pid);
                out.push(k);
            }
        }
        out
    }
}
