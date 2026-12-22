//! git that talks to a remote (store/git_remote.rs): SSH is told to never ask, an SSH command you set is kept, and a
//! remote that never answers is given up on at the command's time limit, in plain words.
use crate::common;
use super::script;
use common::*;
use serde_json::json;
use std::path::Path;
use sw::flow::git::{drop_remote_branch, remote_head};
use sw::json::*;
use sw::store::fetch::quiet_git;
use sw::store::files::dir_of;
use sw::store::repos::{git_full, git_full_env, git_slow};

/// The variables git takes an SSH command from, unset for one test and put back when it ends, passed or not.
struct Ssh(Vec<(&'static str, Option<std::ffi::OsString>)>);
impl Ssh {
    fn unset() -> Ssh { let v = ["GIT_SSH_COMMAND", "GIT_SSH"].map(|k| (k, std::env::var_os(k))).to_vec(); for (k, _) in &v { unsafe { std::env::remove_var(k) } } Ssh(v) }
    fn set(&self, k: &str, v: &str) { unsafe { std::env::set_var(k, v) } }
}
impl Drop for Ssh { fn drop(&mut self) { for (k, v) in &self.0 { unsafe { match v { Some(v) => std::env::set_var(k, v), None => std::env::remove_var(k) } } } } }

/// What a command git runs sees: git's own prompt, and the SSH command git would take from the environment.
fn seen(root: &Path, env: &[(String, String)]) -> String {
    git(root, &["config", "alias.seen", "!printf '%s|%s' \"$GIT_TERMINAL_PROMPT\" \"$GIT_SSH_COMMAND\""]);
    let (status, out, err) = git_full_env(root, &["seen"], 60000, env);
    assert_eq!(status, 0, "{err}");
    out
}

#[test]
fn a_fetch_or_push_never_asks_neither_git_nor_ssh() {
    let w = world();
    let _ssh = Ssh::unset();
    assert_eq!(seen(&w.root, &[]), "0|ssh -oBatchMode=yes");
    assert_eq!(quiet_git(&w.root, &["seen"], 60000).unwrap(), "0|ssh -oBatchMode=yes");
}

#[test]
fn an_ssh_command_you_set_is_kept_for_a_fetch_or_push() {
    let w = world();
    let ssh = Ssh::unset();
    ssh.set("GIT_SSH", "/opt/my tools/ssh");
    assert_eq!(seen(&w.root, &[]), "0|'/opt/my tools/ssh' -oBatchMode=yes");
    git(&w.root, &["config", "core.sshCommand", "ssh -i ~/.ssh/work"]);
    assert_eq!(seen(&w.root, &[]), "0|ssh -i ~/.ssh/work -oBatchMode=yes", "git reads the setting before GIT_SSH");
    ssh.set("GIT_SSH_COMMAND", "/usr/bin/ssh -p 2222");
    assert_eq!(seen(&w.root, &[]), "0|/usr/bin/ssh -p 2222 -oBatchMode=yes", "git reads the variable before the setting");
    // the repo's own tools may name one too: it is the command's own environment that counts
    assert_eq!(seen(&w.root, &[("GIT_SSH_COMMAND".into(), "ssh -4".into())]), "0|ssh -4 -oBatchMode=yes");
    // a program that may not know ssh's options is run exactly as you wrote it
    ssh.set("GIT_SSH_COMMAND", "my-ssh --work");
    assert_eq!(seen(&w.root, &[]), "0|my-ssh --work");
}

#[test]
fn an_ssh_wrapper_in_the_repos_settings_is_what_git_runs() {
    let w = world();
    let _ssh = Ssh::unset();
    let ran = w.base.join("ran");
    let wrapper = w.base.join("wrapper");
    script(&wrapper, &format!("#!/bin/sh\necho \"$@\" >> '{}'\nexit 1\n", ran.display()));
    git(&w.root, &["config", "core.sshCommand", &wrapper.display().to_string()]);
    git(&w.root, &["config", "ssh.variant", "ssh"]);
    git(&w.root, &["remote", "add", "origin", "git@example.invalid:me/proj.git"]);
    assert_ne!(git_full(&w.root, &["ls-remote", "origin"], 60000).0, 0);
    let args = read(&ran);
    assert!(args.contains("git@example.invalid") && !args.contains("BatchMode"), "{args}");
}

/// A repo whose origin takes a connection and never answers.
fn silent() -> World {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "merge.pushTimeout": "1s" }), ..Default::default() });
    let mute = w.base.join("mute");
    script(&mute, "#!/bin/sh\nexec sleep 30\n");
    for k in ["remote.origin.uploadpack", "remote.origin.receivepack"] { git(&w.root, &["config", k, &mute.display().to_string()]); }
    w
}

#[test]
fn a_git_that_never_answers_is_stopped_and_says_so() {
    let w = silent();
    assert_eq!(git_slow(&w.root, &["ls-remote", "origin"], 1000).unwrap_err().msg, "git ls-remote did not end within 1s");
    assert_eq!(quiet_git(&w.root, &["ls-remote", "origin"], 1000).unwrap_err(), "origin did not answer within 1 seconds");
}

#[test]
fn a_merged_branch_that_origin_does_not_delete_in_time_is_left_and_the_log_says_so() {
    let w = silent();
    let id = w.add("Merged");
    sw::store::tasks::patch(&id, |t| t.put("branch", "work/merged")).unwrap();
    let head = git(&w.root, &["rev-parse", "HEAD"]);
    let began = std::time::Instant::now();
    drop_remote_branch(&w.root, &task(&id), &head);
    assert!(began.elapsed().as_secs() < 20, "stopped at its limit, not when origin gave up");
    let log = read(&dir_of(&id).join("runner.log"));
    assert!(log.contains("work/merged was not deleted at origin: git push did not end within 1s"), "{log}");
}

#[test]
fn a_merged_branch_is_deleted_at_origin_and_asked_about_there() {
    let w = world_with(Opts { repo: true, origin: true, ..Default::default() });
    let id = w.add("Merged");
    sw::store::tasks::patch(&id, |t| t.put("branch", "work/merged")).unwrap();
    git(&w.root, &["push", "-q", "origin", "main:refs/heads/work/merged"]);
    let head = git(&w.root, &["rev-parse", "HEAD"]);
    assert_eq!(remote_head(&w.root, "work/merged"), head);
    drop_remote_branch(&w.root, &task(&id), &head);
    assert_eq!(remote_head(&w.root, "work/merged"), "");
}
