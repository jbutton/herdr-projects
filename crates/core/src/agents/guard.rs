//! The guard on an agent's shell commands: a command that would take down what every agent runs in is refused before
//! it runs (upstream Shepherdr #1302, where a task's agent stopped the live server and every agent with it). Stopping
//! herdr's server or session, updating herdr or this program in place, and `pkill`/`killall` of herdr, Claude Code or
//! Codex. Claude Code asks it before each Bash command (its `PreToolUse` hook, in the settings file the board gives it:
//! adapter.rs, coordinator/pump.rs); exit 2 refuses, with the reason on stderr for the agent to read. Words are read as
//! the shell reads them (guard/shell.rs), so a command that only names one (`grep "herdr server stop"`, a commit
//! message) runs, and one run through a substitution or a variable (`"$(herdr server stop)"`, `x=herdr; $x …`) does not.
use crate::json::*;
pub mod shell;
pub use shell::commands;
use shell::UNKNOWN;

/// The settings entry that asks the guard before each Bash command: `shim` is the program the board's hooks run.
pub fn hook(shim: &str) -> Value {
    json!([{ "matcher": "Bash", "hooks": [{ "type": "command", "command": format!("{} guard", crate::util::shq(shim)), "timeout": 10 }] }])
}

/// Run as Claude Code's `PreToolUse` hook: its call on stdin. 2 with the reason on stderr refuses the command; 0 lets
/// it run, also when the input cannot be read (the guard never stops work it cannot judge).
pub fn entry() -> i32 {
    let mut input = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut input);
    let v: Value = serde_json::from_str(&input).unwrap_or(Value::Null);
    match refused(v.at("tool_input").s("command")) {
        Some(why) => { eprintln!("{why}"); 2 }
        None => 0,
    }
}

/// Why this command may not run, or None.
pub fn refused(command: &str) -> Option<String> {
    for words in commands(command) {
        if let Some(what) = harm(&words, 0) {
            return Some(format!("Refused by the board's guard: `{}` would {what}, and with it every agent, this one too. If it really must run, ask the person to run it themselves.", words.join(" ").replace(UNKNOWN, "")));
        }
    }
    None
}

/// What one simple command would take down. `depth`: how many `sh -c`/`eval` it is inside.
fn harm(words: &[String], depth: usize) -> Option<&'static str> {
    let w = unwrapped(words);
    let prog = w.first()?.rsplit('/').next().unwrap_or("");
    let rest = &w[1..];
    // A program known only when the line runs (`$x` set elsewhere, `"$(which herdr)"`): judged as herdr and as a shell
    // would be, and as what runs the words after it (`$SUDO pkill herdr`).
    if prog.contains(UNKNOWN) { return ["herdr", "sh"].into_iter().find_map(|p| by_program(p, rest, depth)).or_else(|| harm(rest, depth)); }
    by_program(prog, rest, depth)
}

/// What `prog` given the words `rest` would take down.
fn by_program(prog: &str, rest: &[String], depth: usize) -> Option<&'static str> {
    let plain: Vec<&str> = rest.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect();
    let low = |s: &str| s.to_lowercase();
    match prog {
        "herdr" => {
            if plain.windows(2).any(|p| p == ["server", "stop"]) { return Some("stop herdr's server"); }
            if plain.windows(2).any(|p| p[0] == "session" && (p[1] == "stop" || p[1] == "delete")) { return Some("stop a herdr session"); }
            if plain.first() == Some(&"update") { return Some("replace herdr while it runs"); }
            None
        }
        "herdr-projects" if plain.first() == Some(&"update") => Some("replace the board while it runs"),
        "pkill" | "killall" if rest.iter().any(|a| ["herdr", "claude", "codex"].iter().any(|n| low(a).contains(n))) => Some("end the processes every agent runs in"),
        "launchctl" | "systemctl" if rest.iter().any(|a| low(a).contains("herdr")) && plain.iter().any(|a| ["stop", "kill", "bootout", "unload", "remove", "disable", "restart"].contains(a)) => Some("stop herdr's service"),
        // A command given to a shell, or to eval, as one word: its own commands are judged the same way.
        "sh" | "bash" | "zsh" | "dash" if depth < 3 => {
            let i = rest.iter().position(|a| a.starts_with('-') && !a.starts_with("--") && a.contains('c'))?;
            commands(rest.get(i + 1)?).into_iter().find_map(|c| harm(&c, depth + 1))
        }
        "eval" if depth < 3 => commands(&rest.join(" ")).into_iter().find_map(|c| harm(&c, depth + 1)),
        _ => None,
    }
}

/// The command without what only runs it: variables set before it, the shell's own words before a command (`if`,
/// `then`, `do`, `!`, `{` and their kin), and `sudo`, `env`, `command`, `builtin`, `exec`, `nohup`, `time`, `nice` and
/// `timeout` with their own options.
fn unwrapped(words: &[String]) -> &[String] {
    const RUNS: [&str; 17] = ["sudo", "env", "command", "builtin", "exec", "nohup", "time", "nice", "if", "then", "else", "elif", "while", "until", "do", "!", "{"];
    let mut i = 0;
    while i < words.len() {
        let w = words[i].as_str();
        if shell::assignment(w).is_some() || RUNS.contains(&w) { i += 1; continue; }
        if w == "timeout" { i += 1; if i < words.len() && !words[i].starts_with('-') { i += 1; } continue; }
        // An option of one of those wrappers (`env -u X`, `sudo -E`, `nice -n 5`): skipped with the word after it when
        // the option takes one.
        if i > 0 && w.starts_with('-') { i += 1; if ["-u", "-n", "-g", "-s", "-k"].contains(&w) { i += 1; } continue; }
        // `timeout`'s duration, after its options (`timeout -s KILL 5 …`).
        if i > 0 && words[i - 1..].len() > 1 && w.trim_end_matches(['s', 'm', 'h', 'd']).parse::<f64>().is_ok() { i += 1; continue; }
        break;
    }
    &words[i.min(words.len())..]
}

#[cfg(test)]
mod tests {
    use super::refused;
    fn no(c: &str) { assert!(refused(c).is_some(), "should be refused: {c}"); }
    fn ok(c: &str) { assert_eq!(refused(c), None, "should run: {c}"); }

    #[test]
    fn what_takes_down_every_agent_is_refused() {
        for c in ["herdr server stop", "/Users/x/.local/bin/herdr server stop", "HERDR_SESSION=test herdr server stop", "herdr --session live server stop",
            "cd /tmp && herdr server stop", "true; herdr server stop", "echo $(herdr server stop)", "herdr update", "herdr session stop default",
            "herdr session delete live", "herdr-projects update", "pkill herdr", "pkill -f herdr-projects", "killall claude", "pkill -9 -f 'codex'",
            "sudo killall herdr", "env -u X herdr server stop", "timeout 5 herdr server stop", "timeout -s KILL 5 herdr server stop", "nohup herdr update &", "sh -c 'herdr server stop'",
            "bash -lc \"sleep 1; pkill herdr\"", "eval herdr server stop", "launchctl bootout gui/501/dev.herdr.server", "systemctl --user stop herdr"] { no(c); }
        let why = refused("herdr server stop").unwrap();
        assert!(why.contains("`herdr server stop` would stop herdr's server") && why.contains("ask the person"), "{why}");
    }

    #[test]
    fn a_command_that_only_names_one_runs() {
        for c in ["grep -rn \"herdr server stop\" docs", "git commit -m 'never run herdr server stop'", "echo herdr update", "herdr server reload-config",
            "herdr agent prompt w1 'please update the docs'", "herdr session list", "herdr-projects list", "herdr-projects show 12", "pkill -f my-dev-server",
            "kill 1234", "cargo test herdr_server_stop", "rg 'pkill herdr' crates", "herdr status server", "ls herdr update", ""] { ok(c); }
    }

    #[test]
    fn what_runs_through_a_substitution_or_a_variable_is_refused() {
        for c in ["echo \"$(herdr server stop)\"", "echo \"`herdr server stop`\"", "x=herdr; $x server stop", "x=herdr && \"${x}\" server stop",
            "export H=/usr/local/bin/herdr; $H update", "c=\"herdr server stop\"; $c", "c='herdr server stop'; sh -c \"$c\"",
            "\"$(command -v herdr)\" server stop", "`which herdr` server stop", "$HERDR server stop", "$SUDO pkill herdr", "$SHELL -c 'herdr server stop'",
            "echo ${x:-$(herdr update)}", "echo $((1 + $(herdr server stop)))", "$'herdr' server stop", "if true; then herdr server stop; fi",
            "while :; do pkill herdr; done", "{ herdr server stop; }", "! herdr update", "cat <<EOF\n$(herdr server stop)\nEOF",
            "cat <<'EOF'\nnothing\nEOF\nherdr server stop", "(( x << 2 ))\nherdr server stop"] { no(c); }
        let why = refused("x=herdr; $x server stop").unwrap();
        assert!(why.contains("`herdr server stop` would stop herdr's server"), "{why}");
        let why = refused("\"$(which herdr)\" server stop").unwrap();
        assert!(why.contains("`$(…) server stop` would stop herdr's server"), "{why}");
    }

    #[test]
    fn a_heredoc_and_a_single_quoted_substitution_are_not_commands() {
        for c in ["echo '$(herdr server stop)'", "x=herdr; echo $x server stop", "echo \"$HOME\" && ls $TMPDIR", "$EDITOR notes.md",
            "git commit -m \"$(cat <<'EOF'\nDocs: never run `herdr server stop`\n\nherdr server stop is refused.\nEOF\n)\"",
            "cat <<EOF > notes.md\nherdr server stop\npkill herdr\nEOF", "grep -c stop <<< \"herdr server stop\"", "x=1 herdr session list"] { ok(c); }
        assert_eq!(super::commands("x=a; echo \"$x\" $x ${y} \"$(b c)\""), vec![vec!["x=a"], vec!["b", "c"], vec!["echo", "a", "a", "\u{3}$y", "\u{3}$(…)"]]);
    }

    #[test]
    fn words_are_read_as_the_shell_reads_them() {
        assert_eq!(super::commands("a 'b c' \"d\\\"e\" f\\ g; h | i && j"), vec![vec!["a", "b c", "d\"e", "f g"], vec!["h"], vec!["i"], vec!["j"]]);
    }
}
