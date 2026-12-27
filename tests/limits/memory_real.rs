//! limit.memory on real processes: a small program that takes memory in steps (this test program, or a copy of it) is
//! found and ended below the board's own run and where its parent has ended, one that is not the task's is left; what
//! is measured is what a process holds, not its resident size; an id is checked again before a signal.
use crate::common;
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use sw::json::*;
use sw::leftovers::procs::{end_seen, family::{seen, Proc}};
use sw::limits::memory::look;
use sw::memory::{held, MB};

/// Set: this test program takes so many MB, in steps of 10, and then waits a minute.
const HOG: &str = "HERDR_PROJECTS_TEST_HOG";
#[test]
fn real_programs_a_program_that_takes_memory_in_steps() {
    let Some(most) = std::env::var(HOG).ok().and_then(|v| v.parse::<usize>().ok()) else { return };
    let mut taken: Vec<Vec<u64>> = vec![];
    while taken.len() * 10 < most { taken.push((0..10 * MB / 8).map(|i| i.wrapping_mul(0x9E37_79B9_7F4A_7C15)).collect()); }
    std::thread::sleep(std::time::Duration::from_secs(60));
    std::hint::black_box(&taken);
}
/// A copy of this test program: a run of the board's own program is never the task's.
fn program(w: &World) -> PathBuf {
    let p = w.base.join("bin/hog");
    if !p.exists() { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); crate::common::programs::copy_program(std::env::current_exe().unwrap(), &p); }
    p
}
const ME: &str = "limits::memory_real::real_programs_a_program_that_takes_memory_in_steps";
fn hog(w: &World, mb: usize, dir: &Path) -> Command {
    let mut c = Command::new(program(w));
    c.args([ME, "--exact", "-q"]).env(HOG, mb.to_string()).env_remove("TMPDIR").current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c
}
/// Wait until it holds that much.
fn grown(pid: i32, mb: u64) { assert!((0..1500).any(|_| { if held(pid).unwrap_or(0) > mb * MB { return true; } std::thread::sleep(std::time::Duration::from_millis(20)); false }), "{pid} holds {:?}", held(pid)); }
fn ended(c: &mut Child) -> bool { (0..100).any(|_| { if c.try_wait().unwrap().is_some() { return true; } std::thread::sleep(std::time::Duration::from_millis(20)); false }) }
fn working(w: &World) -> Obj {
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Hungry");
    delegate(&id);
    settle(&id)
}
fn low() -> World { world_with(Opts { repo: true, settings: json!({ "limit.memory": "30m" }), ..Default::default() }) }

#[test]
fn real_programs_one_whose_parent_ended_is_ended_one_under_the_limit_and_one_that_is_not_the_task_s_are_not() {
    let w = low();
    let t = working(&w);
    let tree = PathBuf::from(t.s("worktree"));
    // started in the worktree by a shell that has ended: the system is its parent now
    let c = hog(&w, 40, &tree);
    let o = Command::new("sh").arg("-c").arg(r#""$@" </dev/null >/dev/null 2>&1 & echo $!"#).arg("sh").arg(c.get_program()).args(c.get_args()).env(HOG, "40").current_dir(&tree).output().unwrap();
    let left: i32 = String::from_utf8_lossy(&o.stdout).trim().parse().unwrap();
    let mut small = hog(&w, 10, &tree).spawn().unwrap();
    let mut yours = hog(&w, 40, &w.base).spawn().unwrap(); // from another folder, and not started for the task
    let mut editor = hog(&w, 40, &tree).spawn().unwrap(); // in the worktree, but the one that started it (this test) still runs
    grown(editor.id() as i32, 38); grown(left, 38); grown(yours.id() as i32, 38); grown(small.id() as i32, 10);
    look();
    let running = sw::herdr::procs::running(left as i64);
    let kept = small.try_wait().unwrap().is_none() && yours.try_wait().unwrap().is_none() && editor.try_wait().unwrap().is_none();
    for c in [&mut small, &mut yours, &mut editor] { let _ = c.kill(); let _ = c.wait(); }
    unsafe { if running { libc::kill(left, libc::SIGKILL); } }
    assert!(!running && kept, "ended: {}, the others kept: {kept}", !running);
    let t = task(t.s("id"));
    assert_eq!((t.s("stage"), t.at("memory").arr("ended").len()), ("working", 1), "{}", t.at("memory"));
    let said = prompts(&w, t.at("link").s("pane")).pop().unwrap();
    assert!(said.contains("ended a program this task started") && said.contains("bin/hog") && said.contains("at most 30 MB"), "{said}");
}

#[test]
fn real_programs_what_the_repo_s_check_started_is_ended_with_what_it_runs_and_the_check_s_output_says_why() {
    let w = low();
    let id = working(&w).t("id");
    // the board's own run for the task is this process: what it started is the task's, wherever it runs
    sw::store::tasks::patch(&id, |t| { t.put("stage", "checking"); let mut m = sw::store::files::marker(); m.put("job", "finish"); t.put("runner", m); }).unwrap();
    let mut check = hog(&w, 40, &w.base).spawn().unwrap();
    grown(check.id() as i32, 38);
    look();
    assert!(ended(&mut check));
    let out = sw::limits::memory::tell::with_ended(&id, "1 test failed");
    assert!(out.starts_with("1 test failed\n\nThe board ended a program of the repo's check, because it took too much memory: `"), "{out}");
    assert_eq!(sw::limits::memory::tell::with_ended(&id, "again"), "again", "said once");
}

#[test]
fn real_programs_an_id_is_asked_for_again_before_each_signal() {
    let w = world();
    let mut c = hog(&w, 10, &w.base).spawn().unwrap();
    let p = seen(c.id() as i32).unwrap();
    assert_eq!((p.up, seen(p.pid)), (std::process::id() as i32, Some(p.clone())));
    assert!(end_seen(&[Proc { born: "another moment".into(), ..p.clone() }]).is_empty());
    assert!(c.try_wait().unwrap().is_none(), "the id means another process than the one seen: not touched");
    assert!(end_seen(&[p]).is_empty() && ended(&mut c));
}

/// The kernel's own account of this process: what it holds in memory and what of it is compressed, and its resident size.
#[cfg(target_os = "macos")]
fn account() -> (u64, u64, u64) {
    const TASK_VM_INFO: u32 = 22;
    let mut i = [0i32; 94];
    let mut n = 94u32;
    #[allow(deprecated)]
    let r = unsafe { libc::task_info(libc::mach_task_self(), TASK_VM_INFO, i.as_mut_ptr(), &mut n) };
    assert_eq!(r, 0);
    let at = |k: usize| (i[k] as u32 as u64) | ((i[k + 1] as u32 as u64) << 32);
    // task_vm_info: virtual size, regions and page size, then 64-bit counts: resident is the first, internal the fifth,
    // compressed the fourteenth
    (at(12), at(30), at(4))
}
#[cfg(target_os = "macos")]
#[test]
fn compressed_memory_counts_on_macos_and_what_is_only_resident_does_not() {
    let _one = one_at_a_time();
    let me = std::process::id() as i32;
    let own: Vec<u64> = (0..40 * MB / 8).collect();
    let (internal, compressed, _) = account();
    let holds = held(me).unwrap();
    assert!(holds + 4 * MB >= internal + compressed && holds >= 40 * MB, "{holds} of {internal} and {compressed} compressed");
    // pages of a file make the resident size grow, and are nothing the process holds
    let f = std::env::temp_dir().join(format!("swt-mapped-{me}"));
    std::fs::write(&f, vec![7u8; 60 * MB as usize]).unwrap();
    let file = std::fs::File::open(&f).unwrap();
    let before = (account().2, held(me).unwrap());
    let len = 60 * MB as usize;
    let map = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_PRIVATE, std::os::fd::AsRawFd::as_raw_fd(&file), 0) };
    assert_ne!(map, libc::MAP_FAILED);
    let sum: u64 = (0..len).step_by(4096).map(|i| unsafe { *(map as *const u8).add(i) } as u64).sum();
    let after = (account().2, held(me).unwrap());
    unsafe { libc::munmap(map, len); }
    let _ = std::fs::remove_file(&f);
    assert!(sum > 0 && after.0 >= before.0 + 40 * MB, "resident {before:?} {after:?}");
    assert!(after.1 < before.1 + 20 * MB, "held {before:?} {after:?}");
    std::hint::black_box(&own);
}
