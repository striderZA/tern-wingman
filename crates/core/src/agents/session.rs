//! Which conversation a launch line names, and the launch line that reopens it. One rule for every kind, read from the
//! kind's own rows: `session` (the arguments that name a new conversation) and `resume` (the arguments that reopen one),
//! each taken as a flag with its id after it (`--session-id {}`) or as a subcommand (codex's `resume {}`). A subcommand is
//! only the first word of a line. Nothing here starts a program or reads a file.
//!
//! A reopen is never given an empty id: an id the board does not know yet (codex, opencode) reopens nothing, because a
//! bare `resume` or `--continue` would pick a conversation of its own choosing, and that may be another task's. A launch
//! that carries a switch which would run another conversation or detach the pane (`NEVER`) is not reopened by id at all.
use super::kinds::{fill, kind};

/// Switches a reopen must never carry: each picks a conversation of its own choosing, runs the agent detached, or forks it.
pub const NEVER: [&str; 7] = ["--continue", "-c", "--last", "--bg", "--background", "--fork", "--fork-session"];
/// Codex takes `-c key=value` as a config override, not a continue switch, so its list leaves `-c` out.
const NEVER_CODEX: [&str; 6] = ["--continue", "--last", "--bg", "--background", "--fork", "--fork-session"];
fn never(name: &str) -> &'static [&'static str] { if name == "codex" { &NEVER_CODEX } else { &NEVER } }

/// The flags that name a conversation in a kind's launch line: its `session` and `resume` rows with an id after them.
fn flags(name: &str) -> Vec<&'static str> {
    let Some(k) = kind(name) else { return vec![] };
    [k.session, k.resume].into_iter().filter(|t| t.len() == 2 && t[1] == "{}").map(|t| t[0]).collect()
}
/// Whether word `i` of a line is one of the session flags. A subcommand (no dash) counts only as the first word.
fn names(flags: &[&str], args: &[String], i: usize) -> bool { flags.contains(&args[i].as_str()) && (args[i].starts_with('-') || i == 0) }

/// The conversation a launch line names (`--session-id <id>`, `--resume <id>`, codex's `resume <id>`, opencode's
/// `--session <id>`): the id, or "" when the line names none. The first such flag decides.
pub fn named_by(name: &str, args: &[String]) -> String {
    let f = flags(name);
    (0..args.len()).find(|&i| names(&f, args, i)).and_then(|i| args.get(i + 1)).cloned().unwrap_or_default()
}
/// The launch line without its session flags, each with its id: what a reopen adds its own to.
pub fn without_session(name: &str, args: &[String]) -> Vec<String> {
    let f = flags(name);
    let mut out = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        if names(&f, args, i) { i += 2; continue; }
        out.push(args[i].clone());
        i += 1;
    }
    out
}
/// Whether a launch line carries a switch a reopen must never have (`NEVER`).
pub fn conflicting(name: &str, args: &[String]) -> bool { args.iter().any(|a| never(name).contains(&a.as_str())) }
/// The launch line that reopens `session`: the kind's resume arguments placed where start.rs places them (after its lead),
/// the rest of the launch as it was, and no other session flag. None when the kind cannot be reopened by id, the id is
/// not known yet, or the launch carries a switch a reopen must never have.
pub fn reopen_line(name: &str, args: &[String], session: &str) -> Option<Vec<String>> {
    let k = kind(name)?;
    if session.is_empty() || k.resume.is_empty() || conflicting(name, args) { return None; }
    let mut out = without_session(name, args);
    let at = k.lead.len().min(out.len());
    out.splice(at..at, fill(k.resume, session));
    Some(out)
}

/// The one OpenCode session a launch made: from OpenCode's own listing (`session list --format json`), the only session in
/// the launch's folder created at or after the launch's start and not held by another launch. Zero matches and several both
/// give an error, so nothing is learned until exactly one session is the launch's.
pub fn opencode_session_of(listing: &str, cwd: &str, started: i64, held: &dyn Fn(&str) -> bool) -> Result<String, String> {
    let listed: Vec<crate::json::Value> = serde_json::from_str(listing).map_err(|e| format!("opencode's session list is not JSON ({e})"))?;
    let want = folder(cwd);
    let found: Vec<String> = listed.iter()
        .filter(|s| folder(s["directory"].as_str().unwrap_or("")) == want && s["created"].as_i64().is_some_and(|c| c >= started))
        .filter_map(|s| s["id"].as_str().map(String::from))
        .filter(|id| !held(id))
        .collect();
    match found.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err("no OpenCode session was created in this folder since the launch yet".into()),
        many => Err(format!("{} OpenCode sessions were created in this folder since the launch: none is the launch's", many.len())),
    }
}
/// A folder compared the way Windows and POSIX write it: separators, a trailing one, and case (Windows folders).
fn folder(p: &str) -> String { let p = p.replace('\\', "/"); let p = p.trim_end_matches('/'); if cfg!(windows) { p.to_ascii_lowercase() } else { p.to_string() } }
