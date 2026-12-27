//! How a task's agent is started in its tab. The board writes what to run (program, arguments, the task's environment, the
//! session it names) to `<data>/launch/<name>.json` (and `<session>.json`), and the tab runs the program and arguments
//! themselves, so Tern knows it for omp and runs the same line again after a restart (omp reopens the session its
//! `--session-id` names; when Tern holds a session handle and adds `--resume`, the plugin's `reopen` filter takes
//! `--session-id` off, the two cannot be combined). The pane's environment is the task's: the plugin
//! sets it from the launch of the session as the tab spawns (the `spawn` filter), also on a restart.
//! A launch Tern may restore must be interactive: omp never starts in print mode or with a prompt on the command line,
//! because a restart would replay that prompt (WNG-64 P4).
use crate::json::*;
use crate::store::files::{data_dir, read_obj, write_private};
use std::path::PathBuf;

/// What is to run: `program args…` with `env` added, in `cwd`; `session` is the omp session this launch names (or
/// resumes), which a later restore must name too (exec.rs in flow).
pub struct Spec { pub name: String, pub program: String, pub args: Vec<String>, pub env: Vec<(String, String)>, pub cwd: String, pub session: String }

/// A name that cannot leave the launch folder: letters, digits, `-` and `_`.
pub fn name_ok(name: &str) -> bool { !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') }
fn dir() -> PathBuf { data_dir().join("launch") }
pub fn spec_file(name: &str) -> PathBuf { dir().join(format!("{name}.json")) }
/// The same launch under the session it names, for the plugin, which is told only the session of a tab.
pub fn session_file(session: &str) -> PathBuf { dir().join(format!("{session}.json")) }

pub fn write_spec(s: &Spec) -> Result<(), String> {
    if !name_ok(&s.name) { return Err(format!("`{}` is not a name the board gives an agent", s.name)); }
    check_omp_launch(&s.program, &s.args)?;
    let env: Obj = s.env.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
    let v = json!({ "name": s.name, "program": s.program, "args": s.args, "env": env, "cwd": s.cwd, "session": s.session });
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    write_private(&spec_file(&s.name), v.to_string().as_bytes()).map_err(|e| e.msg)?;
    // Told by the session too: the plugin gives a tab its environment when it starts (spawn filter), and after a restart
    // the only thing it is told of the pane is the session Tern opens again.
    if !s.session.is_empty() && name_ok(&s.session) { write_private(&session_file(&s.session), v.to_string().as_bytes()).map_err(|e| e.msg)?; }
    Ok(())
}
pub fn read_spec(name: &str) -> Option<Spec> {
    if !name_ok(name) { return None; }
    let o = read_obj(&spec_file(name))?;
    if o.s("name") != name || o.s("program").is_empty() { return None; }
    Some(Spec { name: name.into(), program: o.t("program"), args: strings(o.at("args")), env: o.o("env").map(|e| e.iter().map(|(k, v)| (k.clone(), text(v))).collect()).unwrap_or_default(), cwd: o.t("cwd"), session: o.t("session") })
}
/// What a tab runs to start the agent: its program and arguments as written, so Tern knows the pane for omp. The task's
/// environment is not on the line: the plugin gives it to the tab as it starts.
pub fn argv(s: &Spec) -> Vec<String> { std::iter::once(s.program.clone()).chain(s.args.iter().cloned()).collect() }
pub fn relink_file(name: &str) -> PathBuf { dir().join(format!("{name}.relink")) }
/// omp options that take the next word as their value (omp --help): their values are not prompts.
const OMP_VALUE: &[&str] = &[
    "--model", "--smol", "--slow", "--plan", "--preset", "--prewalk-into", "--plan-yolo-into", "--provider", "--api-key",
    "--provider-session-id", "--prompt-cache-key", "--system-prompt", "--system-prompt-template", "--append-system-prompt",
    "--agent-name", "--profile", "--alias", "--cwd", "--mode", "--config", "--add-dir", "-r", "--resume", "--session",
    "--restore", "--fork", "--session-dir", "--session-id", "--models", "--tools", "--thinking", "--service-tier", "--hook",
    "-e", "--extension", "--trusted-extension", "--plugin-dir", "--skills", "--skill", "--only-mcp", "--export",
    "--spinner-interval", "--max-fps", "--motion", "--prepaint", "--max-time", "--output-schema", "--output-schema-mode",
    "--warn-cost", "--max-cost", "--approval-mode",
];
/// Switches a board launch may not carry: they pick another conversation or conflict with the flag Tern appends on restore.
const OMP_CONFLICT: &[&str] = &["-c", "--continue", "--restore", "--fork", "--session", "-r"];
fn is_omp(program: &str) -> bool { program.rsplit(['/', '\\']).next().unwrap_or(program).trim_end_matches(".exe").eq_ignore_ascii_case("omp") }
/// Why these omp arguments are not an interactive launch with no prompt, if they are not. `board`: also refuse the
/// switches a launch the board writes must not carry (a restored command may legitimately have `--restore`).
fn omp_problem(args: &[String], board: bool) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--" {
            if i + 1 < args.len() { return Err(format!("omp must start interactively: the launch carries a prompt (`{}`); a restored pane would replay it", args[i + 1])); }
            return Ok(());
        }
        let (name, inline) = match a.split_once('=') { Some((n, v)) => (n, Some(v)), None => (a, None) };
        if a == "-p" || (a.starts_with("-p") && !a.starts_with("--")) || name == "--print" {
            return Err(format!("omp must start interactively: the launch carries print mode (`{a}`); a restored pane would replay it"));
        }
        if name == "--goal" { return Err(format!("omp must start interactively: the launch carries a prompt (`{a}`); a restored pane would replay it")); }
        if board && (OMP_CONFLICT.contains(&name) || (a.starts_with('-') && !a.starts_with("--") && a.len() > 1 && a[1..].contains('c'))) {
            return Err(format!("omp launch cannot carry `{name}`: it picks another conversation or conflicts with a restored pane"));
        }
        if name == "--mode" {
            let value = inline.or_else(|| args.get(i + 1).map(String::as_str)).unwrap_or("");
            if !value.is_empty() && value != "text" { return Err(format!("omp must start interactively: `--mode {value}` is not a terminal chat; a restored pane cannot come back the same way")); }
            i += if inline.is_some() { 1 } else { 2 };
            continue;
        }
        if OMP_VALUE.contains(&name) {
            if inline.is_some() { i += 1; } else { i += 2; }
            continue;
        }
        if a.starts_with('-') && a.len() > 1 { i += 1; continue; }
        return Err(format!("omp must start interactively: the launch carries a prompt (`{a}`); a restored pane would replay it"));
    }
    Ok(())
}
/// Refuse a board launch that is not an interactive omp chat with no prompt on its command line. Non-omp programs pass.
pub fn check_omp_launch(program: &str, args: &[String]) -> Result<(), String> {
    if !is_omp(program) { return Ok(()); }
    omp_problem(args, true).map_err(|m| format!("{m}; nothing was started"))
}
/// Whether a command line Tern reports for an omp pane carries print mode or a prompt.
pub fn omp_command_is_prompt(command: &str) -> bool {
    let words = shell_words(command);
    let Some(at) = words.iter().position(|w| is_omp(w)) else { return false };
    omp_problem(&words[at + 1..], false).is_err()
}
/// Splits a command line into words as the shells do for the flags inspected here: quotes group, and a backslash
/// escapes the next character outside single quotes. Only used to find print/prompt arguments, never to run anything.
pub fn shell_words(line: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut has = false;
    let mut quote: Option<char> = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == q { quote = None; }
                else if q == '"' && c == '\\' { if let Some(n) = chars.next() { cur.push(n); has = true; } }
                else { cur.push(c); has = true; }
            }
            None => match c {
                '\'' | '"' => { quote = Some(c); has = true; }
                '\\' => { if let Some(n) = chars.next() { cur.push(n); has = true; } }
                c if c.is_whitespace() => { if has { out.push(std::mem::take(&mut cur)); has = false; } }
                c => { cur.push(c); has = true; }
            },
        }
    }
    if has { out.push(cur); }
    out
}
/// The same as the line a shell reads: a word that needs it is quoted (a PowerShell line calls a quoted program with `&`).
pub fn command_line(argv: &[String]) -> String {
    let shell = crate::util::pane_shell();
    let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./\\-".contains(c) && !(c == '\\' && shell == crate::util::Shell::Posix));
    let words: Vec<String> = argv.iter().map(|a| if plain(a) { a.clone() } else { crate::util::shell_word(a, shell) }).collect();
    let call = shell == crate::util::Shell::PowerShell && argv.first().is_some_and(|a| !plain(a));
    format!("{}{}", if call { "& " } else { "" }, words.join(" "))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn a(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn an_interactive_board_launch_with_values_is_accepted() {
        for args in [
            a(&["--session-id", "s-1", "--auto-approve"]),
            a(&["--resume", "s-1", "--model", "openai/gpt-5", "--thinking", "high"]),
            a(&["--session-id", "s-1", "-e", "C:/tmp with space/hook.ts", "--append-system-prompt", "Do not use -p or --print; that is prose"]),
            a(&["--session-id", "s-1", "--approval-mode=always-ask", "--models=a,b"]),
            a(&["--append-system-prompt", "--goal"]), // the option's value is not another option
        ] {
            assert_eq!(check_omp_launch("omp", &args), Ok(()), "{args:?}");
        }
        assert_eq!(check_omp_launch("C:/bin/omp.exe", &[]), Ok(()));
        assert_eq!(check_omp_launch("other", &a(&["-p", "hi"])), Ok(()), "only omp is checked");
    }
    #[test]
    fn print_mode_goal_and_positional_prompts_are_refused() {
        for args in [
            a(&["-p", "List all .ts files"]),
            a(&["--print", "do it"]),
            a(&["--session-id", "s-1", "-p"]),
            a(&["--session-id", "s-1", "--print=yes"]),
            a(&["--goal", "Investigate the importer"]),
            a(&["--session-id", "s-1", "--goal=Investigate"]),
            a(&["--session-id", "s-1", "List all .ts files"]),
            a(&["--session-id", "s-1", "--", "List all .ts files"]),
            a(&["--session-id", "s-1", "--mode", "json", "--print"]),
            a(&["--mode=json"]),
        ] {
            let e = check_omp_launch("omp", &args).unwrap_err();
            assert!(e.contains("interactively") && e.contains("nothing was started"), "{args:?}: {e}");
        }
        // A restore-relevant switch is not a board launch either.
        for args in [a(&["--continue"]), a(&["-c"]), a(&["--restore", "f"]), a(&["--fork", "f"]), a(&["--session", "s"]), a(&["-r", "s"])] {
            let e = check_omp_launch("omp", &args).unwrap_err();
            assert!(e.contains("cannot carry") && e.contains("nothing was started"), "{args:?}: {e}");
        }
    }
    #[test]
    fn a_reported_command_is_checked_for_only_its_prompt_or_print_mode() {
        assert!(omp_command_is_prompt("omp -p 'List all .ts files'"));
        assert!(omp_command_is_prompt("omp --print \"do it\" --session-id s-1"));
        assert!(omp_command_is_prompt("omp --goal 'Investigate'"));
        assert!(omp_command_is_prompt("omp 'List all .ts files'"));
        assert!(omp_command_is_prompt("pwsh -c omp -p 'List all'"));
        assert!(omp_command_is_prompt("omp -- --not-a-flag"));
        for cmd in [
            "omp",
            "omp --session-id s-1 --auto-approve",
            "omp --resume 'C:/omp/sessions/2026_s-1.jsonl' --auto-approve",
            "omp --restore 'C:/omp/sessions/2026_s-1.jsonl'",
            "omp --append-system-prompt 'never use -p or --print' --session-id s-1",
            "omp -e 'C:/tmp/hook file.ts' --thinking high",
            "vim -p notes.txt",
        ] {
            assert!(!omp_command_is_prompt(cmd), "{cmd}");
        }
    }
}
