//! Why an agent's program could not be started, in plain words: what went wrong, the next step, and where to look. Read
//! from what Tern answered and the last lines of the program's terminal, and kept in a log beside the task.
use super::hand_limits::cut_off;
use super::installed::{installed, version_of};
use crate::clock::{iso, now};
use crate::store::failures::is_auth_failure;
use std::path::Path;
use std::sync::LazyLock;

/// How many times the board tries a start again while the shell comes up (the shell is checked for its prompt).
const SHELL_RETRIES: u32 = 3;

/// `short`: what went wrong, a few words. `next`: what to do. `auth`: a login, the human's to fix.
#[derive(Debug, Clone, Default)]
pub struct Why { pub short: String, pub next: String, pub auth: bool }
/// Who was being started and how it is tried again, for the words: its setting (`worker.agent`) and the step that
/// starts it again ("delegate again").
pub struct Start<'a> { pub kind: &'a str, pub setting: &'a str, pub again: &'a str }

static MODEL: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)\bmodel\b[^\n]{0,80}\b(not found|does not exist|doesn't exist|unknown|invalid|not supported|unsupported|not available|isn't available|no access|not allowed)\b|\b(unknown|invalid|unsupported) model\b").unwrap());
static ARG: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)unexpected argument|unknown (option|argument|flag)|unrecognized (option|argument)|invalid (option|argument)").unwrap());
static LOGIN: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)/login\b|sign in with chatgpt|please (log|sign) ?in|select login method|log ?in to (continue|use)|not (logged|signed) in|run [`']?\w+ login").unwrap());

/// The shell said this program is not there, in its own words: `bash: codex: command not found`, `zsh: command not
/// found: codex`, `/usr/local/bin/codex: No such file or directory`, fish's `Unknown command: codex`. Not any such line,
/// which a stray command in the terminal leaves too, nor a file of that name another program did not find (#412).
fn missing_here(program: &str, screen: &str) -> bool {
    let p = regex::escape(program);
    let said = regex::Regex::new(&format!(r"(?im)(^|[\s:])(/\S*/)?{p}: (command not found|not found|no such file or directory)|(command not found|unknown command):? {p}\s*$")).unwrap();
    said.is_match(screen)
}
fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default() }
/// What went wrong and what to do, from Tern's answer (`said`) and the terminal's last lines.
pub fn explain(s: &Start, said: &str, screen: &str) -> Why {
    let all = format!("{said}\n{screen}");
    let k = if s.kind.is_empty() { "the agent's program" } else { s.kind };
    let again = s.again;
    let why = |short: String, next: String| Why { short, next, auth: false };
    if all.contains("too long to hand to Tern") { return why("its message was too long to hand over".into(), format!("Shorten it, then {again}.")); }
    if said.contains("tern program was not found") { return why("Tern was not found".into(), format!("Install Tern so that `tern` runs here, then {again}.")); }
    // Tern's own word that the terminal was not at its prompt is why: a "not found" line on it is from before.
    let not_at_prompt = said.contains("pane_busy") || said.contains("not an available shell") || said.contains("not at its shell prompt");
    // Installing a program the board cannot start yet does not let it start: the remedy is the role's omp setting.
    if !s.kind.is_empty() && !super::adapter::ready(s.kind) {
        return why(format!("{k} cannot be started by the board yet"), format!("Set {} to omp, or choose another program the board can start, then {again}.", s.setting));
    }
    if !s.kind.is_empty() && (!installed(s.kind) || (!not_at_prompt && missing_here(super::kinds::program(s.kind), screen))) {
        return why(format!("{k} is not installed here"), format!("Install {k} so that `{}` runs in a terminal here, or choose another program ({}), then {again}.", super::kinds::program(k), s.setting));
    }
    if cut_off(screen) { return why("its start command was cut off: the terminal's shell was still starting".into(), format!("The board cleared the half-typed command: {again}.")); }
    if all.to_lowercase().contains("no model selected") {
        return why(format!("{k} has no model selected"), format!("Set {} to a model it has (written as {k}/<model>; `tern-wingman models {k}` lists the ones it can use), or log in to {k}, then {again}.", s.setting));
    }
    if said.contains("canonical mode") {
        return why("its terminal's shell was not ready for the start command".into(), format!("The board waited for the shell's prompt and tried {} times. Wait until the task's terminal shows its prompt, then {again}. A shell that is slow to start (its startup file) causes this.", SHELL_RETRIES + 1));
    }
    if LOGIN.is_match(&all) || is_auth_failure(&all) { return Why { short: format!("{k} is not logged in"), next: format!("Run `{k}` in a terminal here and log in, then {again}."), auth: true }; }
    if MODEL.is_match(&all) {
        let short = super::model_refused::read(s.kind, &all).filter(|r| !r.model.is_empty() || !r.signin.is_empty()).map(|r| super::model_refused::say(s.kind, &r)).unwrap_or_else(|| format!("{k} does not know the model it was given"));
        return why(short, format!("Choose a model it has in {} (written as {k}/<model>; `tern-wingman models {k}` lists the ones it can use), or leave the model out, then {again}.", s.setting));
    }
    if ARG.is_match(&all) {
        let v = version_of(s.kind);
        return why(format!("{k}{} does not take one of the board's start arguments", if v.is_empty() { String::new() } else { format!(" {v}") }), format!("Update {k} to its latest version, then {again}."));
    }
    if said.contains("still in use") { return why("its terminal is still in use".into(), format!("End what runs in the task's terminal (or close its terminal), then {again}.")); }
    if said.contains("could not confirm") { return why("its terminal could not be checked".into(), format!("Check that Tern is running and its window is open, then {again}.")); }
    if said.contains("quit as it started") { return why(format!("{k} quit as it started"), format!("Read what it printed (below) and fix that, then {again}.")); }
    if said.contains("did not come up within") { return why(format!("{k} did not come up in time"), format!("Look at its terminal: whatever it shows (a dialog, an error, a model or login problem) is in the way. Deal with that, then {again}.")); }
    if not_at_prompt {
        // Tried again while the shell started (shell_ready.rs): it never came up, or a program runs there.
        let (waited, slow) = if said.contains("(tried ") { (format!("The board waited for the shell's prompt and tried {} times. ", SHELL_RETRIES + 1), ", or wait until it shows its prompt") } else { (String::new(), "") };
        return why("its terminal was not at its shell prompt".into(), format!("{waited}End what runs in the task's terminal (or close it){slow}, then {again}."));
    }
    if said.contains("Tern did not answer") { return why("Tern did not answer in time".into(), format!("Check that Tern is running and answers (`tern ls`), then {again}.")); }
    if said.contains("timed out waiting for agent startup") {
        return why(format!("{k} did not come up within a minute"), format!("Look at its terminal: whatever it shows (an update, a question, an error) is in the way. Deal with that, then {again}."));
    }
    // git's own reason is its "fatal:" or "error:" line: a progress line before it ("Preparing worktree …") is not why it failed.
    let reason = said.lines().map(str::trim).find(|l| l.starts_with("fatal:") || l.starts_with("error:"));
    let first = reason.or_else(|| said.lines().map(str::trim).find(|l| !l.is_empty())).unwrap_or("it could not be started");
    why(first.trim_end_matches('.').chars().take(160).collect(), format!("Fix what Tern reports, then {again}."))
}
/// The whole account: what went wrong, what Tern said, the terminal's last lines, and where to look further.
pub fn detail(w: &Why, said: &str, screen: &str, look: &str, log: &Path) -> String {
    let mut parts = vec![format!("{}.", cap(&w.short))];
    if !said.trim().is_empty() { parts.push(format!("What Tern said: {}", said.trim())); }
    if !screen.trim().is_empty() { parts.push(format!("The last lines of its terminal:\n{screen}")); }
    parts.push(format!("{look}This is also written to {}.", log.display()));
    parts.join("\n\n")
}
/// Kept at the end of the task's own log, so that it can still be read after its terminal is gone.
pub fn log(file: &Path, kind: &str, text: &str) {
    use std::io::Write;
    if let Some(d) = file.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(file).and_then(|mut f| writeln!(f, "{} could not start {kind}:\n{text}\n", iso(now())));
}
/// For a start whose failure holds one line (a reviewer, the Coordinator): the reason and the next step, then what the
/// plugin said, with the whole account in `log`. No terminal is read here: the Tern layer does not read panes yet.
pub fn say(s: &Start, said: &str, log_file: &Path) -> String {
    let w = explain(s, said, "");
    log(log_file, s.kind, &detail(&w, said, "", "", log_file));
    format!("{}. {} What its terminal showed is in {}.\nWhat Tern said: {}", cap(&w.short), w.next, log_file.display(), said.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_git_gives_is_said_not_the_progress_line_before_it() {
        let s = Start { kind: "", setting: "worker.agent", again: "delegate again" };
        let w = explain(&s, "Preparing worktree (new branch 'tw/1-x-2').\nfatal: '/w/1-x' already exists", "");
        assert_eq!(w.short, "fatal: '/w/1-x' already exists");
    }
    #[test]
    fn no_model_selected_is_a_model_failure_not_a_login_failure() {
        // An empty kind skips the installed check (no command, no version file), so this is hermetic and needs no omp.
        let s = Start { kind: "", setting: "worker.agent", again: "delegate again" };
        let said = "started with no model selected after 2 attempts: no turn can run\n\nThe last lines of its terminal:\nNo model selected.\nUse /login, set an API key environment variable, or create agent.db";
        let w = explain(&s, said, "");
        assert_eq!(w.short, "the agent's program has no model selected");
        assert!(!w.auth);
        assert!(w.next.contains("worker.agent") && w.next.contains("delegate again"), "{}", w.next);
    }
}
