//! Processes that run from a folder (a dev server a task's agent or reviewer started in its temporary folder), and
//! stopping them before the folder goes, as stopping a task ends its panes: this user's own processes only, never this
//! one or one it runs under. A process runs from a folder when its working folder or its program is in it. All of it is
//! told by /proc on Linux and by the system's own process information on macOS (procs/mac.rs), with no program started
//! for it. Who runs under whom, and which process an id means: procs/family.rs.
pub mod family;
#[cfg(target_os = "macos")]
mod mac;
use family::{seen, still, Proc};
#[cfg(target_os = "macos")]
use mac::{environ, parent_of, program_of};
#[cfg(target_os = "macos")]
pub use mac::mine;
use std::path::{Path, PathBuf};

fn inside(p: &Path, dir: &Path) -> bool { p.starts_with(dir) }
/// The process a process runs under.
#[cfg(not(target_os = "macos"))]
fn parent_of(pid: i32) -> Option<i32> { std::fs::read_to_string(format!("/proc/{pid}/stat")).ok().and_then(|s| s.rfind(')').and_then(|i| s[i + 2..].split(' ').nth(1).and_then(|x| x.parse::<i32>().ok()))) }
/// A process and the ones it runs under, up to the first.
pub fn line_of(pid: i32) -> Vec<i32> {
    let mut v = vec![pid];
    for _ in 0..64 { match parent_of(*v.last().unwrap()) { Some(up) if up > 1 && !v.contains(&up) => v.push(up), _ => break } }
    v
}
/// The folder a process runs in, where the system tells.
pub fn folder_of(pid: i32) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return mac::folder_of(pid);
    #[cfg(not(target_os = "macos"))]
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}
/// This process and the ones it runs under.
pub fn own_line() -> Vec<i32> { line_of(std::process::id() as i32) }
/// A process that is gone, or a zombie that only waits for its parent to read it.
fn ended(pid: i32) -> bool { !crate::herdr::procs::running(pid as i64) }
/// This user's processes whose working folder or program is in the folder.
fn running_from(dir: &Path) -> Vec<i32> {
    // Linux says so of a folder or a program that was removed since.
    let there = |p: PathBuf| if cfg!(target_os = "linux") { PathBuf::from(p.display().to_string().trim_end_matches(" (deleted)")) } else { p };
    let from = |p: Option<PathBuf>| p.is_some_and(|p| inside(&there(p), dir));
    mine().into_iter().filter(|p| from(folder_of(*p)) || from(program_of(*p))).collect()
}
/// The program a process runs, where the system tells.
#[cfg(not(target_os = "macos"))]
fn program_of(pid: i32) -> Option<PathBuf> { std::fs::read_link(format!("/proc/{pid}/exe")).ok() }
/// This user's processes that run a program of this name.
pub fn programs(name: &str) -> Vec<i32> {
    if let Some(f) = crate::herdr::cli::fake() { return f.programs(name).into_iter().map(|p| p as i32).collect(); }
    mine().into_iter().filter(|p| program_of(*p).is_some_and(|x| x.file_name().is_some_and(|n| n == name)) && !ended(*p)).collect()
}
/// Is it Codex's app server that every Codex shares, or does it run under that one: which pane that is in says nothing.
pub fn under_shared(pid: i32) -> bool {
    line_of(pid).into_iter().any(|p| program_of(p).is_some_and(|x| x.file_name().is_some_and(|n| n == "codex")) && crate::herdr::with_agent::shared(p as i64))
}
/// What runs from the folder now, this process and the ones it runs under left out.
pub fn in_folder(dir: &Path) -> Vec<i32> {
    let dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let own = own_line();
    running_from(&dir).into_iter().filter(|p| !own.contains(p)).collect()
}
/// What runs from the folder that does not run under `under` (a pane's shell: the task's own agent, at rest there).
pub fn in_folder_but(dir: &Path, under: Option<i32>) -> Vec<i32> {
    in_folder(dir).into_iter().filter(|p| under.map(|u| !line_of(*p).contains(&u)).unwrap_or(true)).collect()
}
/// Stop what runs from the folder: asked to end, then, a few seconds on, ended. How many there were.
pub fn stop_in(dir: &Path) -> usize {
    if std::fs::symlink_metadata(dir).map(|m| m.file_type().is_symlink()).unwrap_or(true) { return 0; } // never through a link
    let pids = in_folder(dir);
    end(&pids);
    pids.len()
}
/// End processes: asked to end, then, a few seconds on, ended. Those that still run.
pub fn end(pids: &[i32]) -> Vec<i32> {
    let procs: Vec<Proc> = pids.iter().filter_map(|p| seen(*p)).collect();
    let unseen = pids.iter().copied().filter(|p| !procs.iter().any(|q| q.pid == *p)); // another user's: not the board's to end
    let still_there: Vec<i32> = unseen.filter(|p| !ended(*p)).collect();
    [end_seen(&procs), still_there].concat()
}
/// The same for processes seen before: each is asked for again right before each signal, and an id that means another
/// process by now is not touched.
pub fn end_seen(procs: &[Proc]) -> Vec<i32> {
    for sig in [libc::SIGTERM, libc::SIGKILL] {
        let left: Vec<&Proc> = procs.iter().filter(|p| still(p)).collect();
        if left.is_empty() { break; }
        for p in &left { if still(p) { crate::herdr::procs::signal(p.pid as i64, sig); } }
        for _ in 0..30 { if !left.iter().any(|p| still(p)) { break; } std::thread::sleep(std::time::Duration::from_millis(100)); }
    }
    procs.iter().filter(|p| still(p)).map(|p| p.pid).collect()
}
/// This user's processes started for a task, wherever they run now: their temporary folder (`TMPDIR`, which only a
/// task's agent and reviewers get, temp.rs) is in `tmp`. This program's own runs are left out. macOS shows no other
/// process the environment of Apple's own programs (`/bin/sh`, `/usr/bin/ruby`): those are not found there.
pub fn started_in(tmp: &Path) -> Vec<i32> {
    let real = std::fs::canonicalize(tmp).unwrap_or_else(|_| tmp.to_path_buf());
    let own = own_line();
    let for_task = |env: Vec<u8>| env.split(|b| *b == 0).any(|v| v.strip_prefix(b"TMPDIR=").map(|d| { let d = PathBuf::from(&*String::from_utf8_lossy(d)); inside(&d, tmp) || inside(&d, &real) }).unwrap_or(false));
    mine().into_iter().filter(|p| !own.contains(p) && !ended(*p) && !this_program(*p) && environ(*p).is_some_and(for_task)).collect()
}
/// This user's processes now.
#[cfg(not(target_os = "macos"))]
pub fn mine() -> Vec<i32> {
    use std::os::unix::fs::MetadataExt;
    let me = crate::agents::scratch::uid();
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter(|e| e.metadata().map(|m| m.uid() == me).unwrap_or(false)).filter_map(|e| e.file_name().to_str().and_then(|n| n.parse::<i32>().ok())).collect()
}
/// The environment a process was started with, `KEY=value` each ended by a nul.
#[cfg(not(target_os = "macos"))]
fn environ(pid: i32) -> Option<Vec<u8>> { std::fs::read(format!("/proc/{pid}/environ")).ok() }
/// Does the process run this program (the board's own runs: a keeper, a task's runner)? Linux: the program /proc
/// names; macOS: the one the system started it with.
pub fn this_program(pid: i32) -> bool {
    #[cfg(target_os = "macos")]
    return mac::program_of(std::process::id() as i32).is_some_and(|me| mac::program_of(pid) == Some(me));
    #[cfg(not(target_os = "macos"))]
    {
        let exe = |p: &str| std::fs::read_link(p).ok();
        cfg!(target_os = "linux") && exe("/proc/self/exe").is_some() && exe(&format!("/proc/{pid}/exe")) == exe("/proc/self/exe")
    }
}
/// Does the process run under one of `under` (the shells of a task's panes)?
pub fn runs_under(pid: i32, under: &[i32]) -> bool { line_of(pid).iter().any(|p| under.contains(p)) }
