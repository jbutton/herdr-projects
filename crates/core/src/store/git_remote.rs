//! A git command that may talk to a remote, made ready in one place: neither git nor ssh ever asks for anything (nobody
//! sits at the board's own commands to answer), and an SSH command the person has set is kept. Who runs it gives it a
//! time limit (repos.rs, fetch.rs).
use super::repos::git_out;
use crate::util::{env_val, shq};
use std::path::Path;
use std::process::{Command, Stdio};

/// What tells ssh to fail where it would ask (a passphrase, a password, an unknown host).
const BATCH: &str = "-oBatchMode=yes";

/// `git <args>` in `dir`, with these variables besides this process's own: its output piped, nothing to read from.
pub fn remote_git(dir: &Path, args: &[&str], env: &[(String, String)]) -> Command {
    let mut c = Command::new("git");
    c.args(args).current_dir(dir).envs(env.iter().map(|(k, v)| (k, v))).env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(ssh) = ssh_command(dir, env) { c.env("GIT_SSH_COMMAND", ssh); }
    c
}
/// The SSH command for git, told not to ask: the person's own, looked for where git looks and in its order
/// (`GIT_SSH_COMMAND`, `core.sshCommand`, `GIT_SSH`), else plain ssh. None: theirs is another program, which may not
/// know ssh's options, so git finds and runs it as they wrote it.
fn ssh_command(dir: &Path, env: &[(String, String)]) -> Option<String> {
    let var = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).filter(|v| !v.is_empty()).or_else(|| env_val(k));
    let theirs = var("GIT_SSH_COMMAND")
        .or_else(|| git_out(dir, &["config", "--get", "core.sshCommand"]).ok().filter(|v| !v.is_empty()))
        .or_else(|| var("GIT_SSH").map(|p| shq(&p))); // a program's path, not a command line
    match theirs { None => Some(format!("ssh {BATCH}")), Some(c) if is_ssh(&c) => Some(format!("{c} {BATCH}")), Some(_) => None }
}
/// Whether a command line starts OpenSSH's own `ssh`, by whatever path.
fn is_ssh(command: &str) -> bool {
    let c = command.trim_start();
    let program = match c.chars().next() {
        Some(q @ ('\'' | '"')) => c[1..].split(q).next(),
        _ => c.split_whitespace().next(),
    };
    program.is_some_and(|p| p.rsplit('/').next() == Some("ssh"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_ssh_itself_is_given_sshs_option() {
        for c in ["ssh", "ssh -i ~/.ssh/work", "/usr/bin/ssh -4", "'/my tools/ssh' -4", "\"/my tools/ssh\""] { assert!(is_ssh(c), "{c}"); }
        for c in ["", "plink -batch", "my-ssh", "/opt/ssh/wrapper", "A=1 ssh", "'/my tools/ssh-wrapper' ssh"] { assert!(!is_ssh(c), "{c}"); }
    }
}
