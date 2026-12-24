//! `archive.cleanup` through the real program: the archive starts its clean-up as a command of its own, which must take
//! every option the board starts it with; and an archive whose clean-up never ran says so on the task.
use super::*;

/// The program itself, starting its jobs for real; no herdr answers it.
fn program(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_herdr-projects")).args(args).env_remove("HERDR_PROJECTS_INLINE")
        .env("HERDR_SOCKET_PATH", "/nonexistent").env("HERDR_BIN_PATH", "/bin/false").output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}
/// A clean, pushed task whose space is closed already.
fn at_rest(w: &World, title: &str) -> Obj {
    let t = work(w, title, true);
    sw::herdr::Herdr::new(None).workspace_close(t.at("link").s("workspace")).unwrap();
    sw::store::tasks::update(t.s("id"), |t| { t.put("link", json!({ "socket": "/nonexistent" })); Ok(sw::store::tasks::Change::Write) }).unwrap()
}
fn log(id: &str) -> String { std::fs::read_to_string(sw::store::files::dir_of(id).join("runner.log")).unwrap_or_default() }
/// One housekeeping pass, with nothing it waits for between passes.
fn pass(w: &World) {
    let _ = std::fs::remove_dir_all(sw::store::files::data_dir().join("stamps"));
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
}

#[test]
fn real_programs_an_archive_removes_a_clean_pushed_worktree() {
    let w = cleaning();
    let t = at_rest(&w, "real");
    let (code, said) = program(&["archive", t.s("id")]);
    assert_eq!(code, 0, "{said}");
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while (there(&t) || !task(t.s("id")).s("msg").contains("Removed")) && std::time::Instant::now() < end { std::thread::sleep(std::time::Duration::from_millis(50)); }
    let c = task(t.s("id"));
    assert!(!there(&t) && c.s("msg").contains("Removed its worktree") && !c.b("kept"), "{} / {}", c.s("msg"), log(t.s("id")));
    assert!(branch(&w, &t), "its branch stays");
    // and by hand
    let t = at_rest(&w, "hand");
    sw::store::tasks::update(t.s("id"), |t| { t.put("archivedAt", sw::clock::now()); Ok(sw::store::tasks::Change::Write) }).unwrap();
    let (code, said) = program(&["run", "cleanup", t.s("id"), "--archived"]);
    assert!(code == 0 && !there(&t), "{said}");
}

/// Every option the board starts a job with, as the source has them, is one the command line takes.
#[test]
fn real_programs_the_command_line_takes_every_option_a_job_is_started_with() {
    let _w = world();
    let (start, option) = (regex::Regex::new(r"spawn_(?:runner|claimed|loose)\(").unwrap(), regex::Regex::new(r#""(--[a-z-]+)""#).unwrap());
    let (mut found, mut todo) = (std::collections::BTreeSet::new(), ["src", "crates"].map(|d| Path::new(env!("CARGO_MANIFEST_DIR")).join(d)).to_vec());
    while let Some(p) = todo.pop() {
        if p.is_dir() { todo.extend(std::fs::read_dir(&p).unwrap().flatten().map(|e| e.path())); continue; }
        if p.extension().is_none_or(|x| x != "rs") { continue; }
        for l in std::fs::read_to_string(&p).unwrap().lines() {
            if let Some(m) = start.find(l) { found.extend(option.captures_iter(&l[m.end()..]).map(|c| c[1].to_string())); }
        }
    }
    assert!(["--archived", "--force", "--merged", "--relaunch"].iter().all(|o| found.contains(*o)), "the starts were not found: {found:?}");
    for o in &found {
        // before the job's name too: an option never takes the next word for its value
        let (_, said) = program(&["run", o, "no-such-job", "-"]);
        assert_eq!(said, "Unknown job no-such-job\n", "{o}");
    }
}

#[test]
fn an_archive_whose_clean_up_never_ran_says_so_once() {
    let w = cleaning();
    let t = work(&w, "lost", true);
    let id = t.s("id");
    archive::archive(id).unwrap();
    // the job it started ended before it took the task: nothing of it is left but its marker
    sw::runner::JOBS.with(|j| j.borrow_mut().clear());
    sw::store::tasks::update(id, |t| { t.put("runner", json!({ "pid": 999_999_999, "job": "cleanup" })); Ok(sw::store::tasks::Change::Write) }).unwrap();
    pass(&w);
    assert!(!task(id).b("kept"), "it may still be starting");
    sw::clock::advance(31_000);
    pass(&w);
    let c = task(id);
    let why = format!("Kept: {} (its clean-up did not start, or was cut off)", t.s("worktree"));
    assert!(there(&t) && c.s("msg").contains(&why) && c.arr("kept").len() == 1, "{}", c.s("msg"));
    pass(&w);
    assert_eq!(task(id).s("msg").matches("Kept:").count(), 1);
    // restored and archived once more, it goes, and says nothing of that any more
    archive::restore(id).unwrap();
    let c = archived(id);
    assert!(!there(&t) && !c.b("kept") && !c.s("msg").contains("Kept:"), "{}", c.s("msg"));
    sw::clock::advance(31_000);
    pass(&w);
    assert!(!task(id).b("kept"));
}
