//! What the window sees of one pane (`pane.inspect`, answered from `layout.inspect`): whether Tern still lists it, what
//! runs there, whether its shell is at a prompt, and the agents Tern reports on it (their model and omp session file
//! too). The launch guard uses it to refuse typing into a pane that still hosts a program and to decide when a launched
//! omp session is really up: an omp that reports no model selected ("no-model") is alive but cannot take a turn.
use super::launch::omp_command_is_prompt;
use crate::json::*;

/// Shell program names a terminal pane may show while it waits for input.
const SHELLS: &[&str] = &["pwsh", "powershell", "bash", "zsh", "fish", "sh", "dash", "ksh", "mksh", "tcsh", "csh", "nu", "nushell", "cmd", "xonsh"];

/// Whether `program` (a path or a bare name) is a shell.
pub fn is_shell(program: &str) -> bool {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program).trim_end_matches(".exe").to_ascii_lowercase();
    name.is_empty() || SHELLS.contains(&name.as_str())
}

fn live_agents(info: &Value) -> Vec<&Value> {
    info.at("agents").as_array().map(|a| a.iter().filter(|x| !x.s("state").is_empty() && x.s("state") != "exited").collect()).unwrap_or_default()
}

fn describe(a: &Value) -> String {
    let what = [a.s("command"), a.s("state")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    if what.is_empty() { "an agent".into() } else { format!("an agent ({what})") }
}
/// A print-mode (or prompt-carrying) omp command line Tern reports for an agent row: never an interactive board agent.
fn print_mode_row(row: &Value) -> bool { omp_command_is_prompt(&row.s("command")) }
fn print_mode_describe(row: &Value) -> String {
    let cmd = row.s("command");
    if cmd.is_empty() { "an agent with a prompt or print mode".into() } else { format!("an agent with a prompt or print mode ({cmd})") }
}
/// What in the pane makes it unsafe to type a launch line into it: a live agent, a running command, a block that is not
/// a terminal, or a program that is not a shell. None: nothing the inspection says makes it occupied.
pub fn occupied(info: &Value) -> Option<String> {
    if let Some(a) = live_agents(info).into_iter().find(|a| print_mode_row(a)) { return Some(print_mode_describe(a)); }
    if let Some(a) = live_agents(info).into_iter().next() { return Some(describe(a)); }
    if info.b("busy") { return Some("a command is running".into()); }
    let kind = info.s("kind");
    if !kind.is_empty() && kind != "terminal" && kind != "agent" { return Some(format!("a {kind} block is there")); }
    let program = info.s("program");
    if !program.is_empty() && !is_shell(&program) { return Some(format!("{program} is running")); }
    None
}

/// Whether the session file omp reported is the intended one: a path ending `_<session>.jsonl`.
fn file_names(row: &Value, session: &str) -> bool {
    let file = row.s("omp_session_file");
    !file.is_empty() && (session.is_empty() || file.ends_with(&format!("_{session}.jsonl")))
}

/// Whether the tab's launch command names the intended session id.
fn command_names(row: &Value, session: &str) -> bool {
    let cmd = row.s("command");
    !cmd.is_empty() && (session.is_empty() || cmd.contains(session))
}

/// Whether the row explicitly names a different session than the intended one: another omp's file, or a launch command
/// that carries a session flag for another id. A row that names no session (a shell-typed omp, or a command whose
/// flags are not reported) is not foreign evidence.
fn other_session(row: &Value, session: &str) -> bool {
    if session.is_empty() { return false; }
    let file = row.s("omp_session_file");
    if !file.is_empty() && !file.ends_with(&format!("_{session}.jsonl")) { return true; }
    let cmd = row.s("command");
    !cmd.is_empty() && !cmd.contains(session) && (cmd.contains("--session-id") || cmd.contains("--resume"))
}

fn row_matches(row: &Value, session: &str, resume: bool) -> bool {
    if file_names(row, session) { return true; }
    // A resume is only proved live by the session file omp reports (or the transcript's activation); the tab's launch
    // command names the session before omp is up, so a hung resume whose row never reports its file is a no-start.
    if resume { return false; }
    if command_names(row, session) { return true; }
    // No session named: a fresh omp started into a shell, or a command whose flags Tern does not report, is still the
    // program just started on the pane the board checked was free.
    !other_session(row, session)
}

/// omp's placeholder model name when it has no model selected (Tern may append a display glyph).
fn no_model_row(row: &Value) -> bool {
    let m = row.s("model");
    m.trim_end_matches(|c: char| !c.is_ascii_graphic()).trim().eq_ignore_ascii_case("no-model")
}
/// Whether Tern reports a model for the row: a reported model means omp finished starting and selected one.
fn model_reported(row: &Value) -> bool { !row.s("model").trim().is_empty() && !no_model_row(row) }
fn live_row(row: &Value) -> bool { let state = row.s("state"); !state.is_empty() && state != "exited" && !print_mode_row(row) }

fn row_ready(row: &Value, session: &str, resume: bool) -> bool {
    if !live_row(row) || no_model_row(row) { return false; }
    // A resumed session is ready only when omp itself reports that session file: the tab's launch command names the
    // session before omp is up, and a program that hangs or quits on startup never reports it.
    if resume { return file_names(row, session); }
    // A fresh launch is ready when Tern reports a model for it: the row Tern lists from the launch command before omp
    // has started names no model, and an omp that started with no model selected reports its "no-model" placeholder.
    !other_session(row, session) && model_reported(row)
}
/// Whether a live row on the pane reports that omp started with no model selected: it cannot take a turn. A row that
/// names another session is foreign, not this launch's failed program.
pub fn no_model_selected(info: &Value, session: &str) -> bool {
    if !info.b("listed") || info.b("exited") { return false; }
    info.at("agents").as_array().map(|a| a.iter().any(|row| live_row(row) && no_model_row(row) && !other_session(row, session))).unwrap_or(false)
}

/// Positive readiness: the pane is listed and not exited, and Tern reports a live agent on it that is the intended
/// session (or, for a fresh launch that has not reported one yet, the live agent of the clean pane just launched).
pub fn ready(info: &Value, session: &str, resume: bool) -> bool {
    if !info.b("listed") || info.b("exited") { return false; }
    info.at("agents").as_array().map(|a| a.iter().any(|row| row_ready(row, session, resume))).unwrap_or(false)
}

/// A live agent row on the pane that is (or is becoming) the intended one, ready or not: never launch a second agent
/// over it.
pub fn live_match(info: &Value, session: &str, resume: bool) -> bool {
    if !info.b("listed") || info.b("exited") { return false; }
    info.at("agents").as_array().map(|a| a.iter().any(|row| live_row(row) && !no_model_row(row) && row_matches(row, session, resume))).unwrap_or(false)
}

/// A live agent on the pane that names a different session or command than the one launched: another program came up
/// there instead of the intended session. None when there is none, or when the row names no session yet.
pub fn foreign(info: &Value, session: &str) -> Option<String> {
    for row in live_agents(info) {
        if print_mode_row(row) { return Some(print_mode_describe(row)); }
        if !other_session(row, session) { continue; }
        return Some(describe(row));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(rows: Value) -> Value { json!({ "listed": true, "exited": false, "kind": "agent", "program": "omp", "busy": false, "at_prompt": false, "agents": rows }) }
    fn row(command: &str, file: &str, state: &str) -> Value { json!({ "pane": "1", "command": command, "model": "test-model", "omp_session_file": file, "state": state }) }
    fn modeled(command: &str, file: &str, state: &str, model: &str) -> Value { json!({ "pane": "1", "command": command, "model": model, "omp_session_file": file, "state": state }) }

    #[test]
    fn a_resume_is_ready_only_when_omp_reports_the_session_file_or_the_transcript_shows_a_new_activation() {
        let s = "abc-123";
        // The launch command names the session before omp is up: not readiness, and not a live replacement either.
        let cmd_only = info(json!([row("omp --resume abc-123", "", "idle")]));
        assert!(!ready(&cmd_only, s, true));
        assert!(!live_match(&cmd_only, s, true));
        assert!(foreign(&cmd_only, s).is_none());
        // omp reports the session file it reopened.
        let file_only = info(json!([row("omp", "C:/sessions/2026_abc-123.jsonl", "idle")]));
        assert!(ready(&file_only, s, true));
        assert!(live_match(&file_only, s, true));
        // A resumed omp that is alive with no model selected did not reopen the session.
        let no_model = info(json!([modeled("omp --resume abc-123", "C:/sessions/2026_abc-123.jsonl", "idle", "no-model\u{eae7}")]));
        assert!(!ready(&no_model, s, true));
        assert!(!live_match(&no_model, s, true));
        assert!(no_model_selected(&no_model, s));
        // A different session's file or command is foreign.
        let other = info(json!([row("omp --resume other", "C:/sessions/2026_other.jsonl", "idle")]));
        assert!(!ready(&other, s, true));
        assert!(foreign(&other, s).is_some());
    }

    #[test]
    fn a_fresh_launch_waits_for_omp_to_report_its_model_and_refuses_no_model() {
        let s = "new-1";
        // The row Tern lists from the launch command before omp is up is not readiness: no model reported yet.
        let early = info(json!([modeled("omp --session-id new-1", "", "idle", "")]));
        assert!(!ready(&early, s, false));
        assert!(live_match(&early, s, false), "the starting row still stops a second launch");
        assert!(foreign(&early, s).is_none());
        // omp came up with a model (WNG-67's fresh rule, now backed by the model Tern reports).
        for r in [
            modeled("omp --session-id new-1", "C:/s/_new-1.jsonl", "idle", "GLM-5.3-Flash-NVFP4\u{eae7}"),
            modeled("omp", "", "working", "test-model"),
            modeled("", "", "idle", "test-model"),
            row("omp --session-id new-1", "", "idle"),
        ] {
            let i = info(json!([r]));
            assert!(ready(&i, s, false), "{i}");
            assert!(live_match(&i, s, false));
            assert!(foreign(&i, s).is_none());
        }
        // omp is alive but stuck at "No model selected": Tern reports its placeholder model and the session path.
        let no_model = info(json!([modeled("omp --session-id new-1", "C:/s/_new-1.jsonl", "idle", "no-model\u{eae7}")]));
        assert!(!ready(&no_model, s, false));
        assert!(!live_match(&no_model, s, false), "an unusable omp is the failed launch, not a replacement");
        assert!(foreign(&no_model, s).is_none());
        assert!(no_model_selected(&no_model, s));
        let other = info(json!([modeled("omp --session-id old-2", "", "idle", "test-model")]));
        assert!(!ready(&other, s, false));
        assert!(foreign(&other, s).is_some());
        let exited = info(json!([row("omp --session-id new-1", "", "exited")]));
        assert!(!ready(&exited, s, false));
    }

    #[test]
    fn a_print_mode_agent_row_is_never_ready_a_replacement_or_the_agent_we_launched() {
        let s = "new-1";
        for cmd in ["omp -p 'List all .ts files'", "omp --print 'do it'", "omp --goal 'Investigate'", "omp 'List all .ts files'"] {
            let i = info(json!([row(cmd, "", "working")]));
            assert!(!ready(&i, s, false), "{cmd}");
            assert!(!ready(&i, s, true), "{cmd}");
            assert!(!live_match(&i, s, false), "{cmd}");
            assert!(!live_match(&i, s, true), "{cmd}");
            let f = foreign(&i, s).unwrap_or_default();
            assert!(f.contains("print mode") && f.contains(cmd), "{cmd}: {f}");
            let o = occupied(&i).unwrap_or_default();
            assert!(o.contains("print mode") && o.contains(cmd), "{cmd}: {o}");
        }
        // A resumed interactive row with Tern's restore flag is still the intended agent.
        let ok = info(json!([row("omp --restore 'C:/s/2026_new-1.jsonl' --auto-approve", "C:/s/2026_new-1.jsonl", "idle")]));
        assert!(ready(&ok, s, true));
        assert!(foreign(&ok, s).is_none());
    }
    #[test]
    fn an_occupied_pane_names_the_agent_command_or_program_in_use() {
        let a = json!([row("omp --resume old", "C:/s/2026_old.jsonl", "working")]);
        assert!(occupied(&info(a)).unwrap().contains("omp --resume old"));
        assert!(occupied(&json!({ "listed": true, "busy": true })).unwrap().contains("command"));
        assert!(occupied(&json!({ "listed": true, "program": "vim" })).unwrap().contains("vim"));
        assert!(occupied(&json!({ "listed": true, "kind": "browser" })).unwrap().contains("browser"));
        assert!(occupied(&json!({ "listed": true, "kind": "terminal", "program": "pwsh", "busy": false })).is_none());
    }
}
