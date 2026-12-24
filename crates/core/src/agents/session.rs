//! Which conversation a launch line names, and the launch line that reopens it. One rule for every kind, read from the
//! kind's own rows: `session` (the arguments that name a new conversation) and `resume` (the arguments that reopen one),
//! each taken as a flag with its id after it (`--session-id {}`) or as a subcommand (codex's `resume {}`). A subcommand is
//! only the first word of a line. Nothing here starts a program or reads a file.
//!
//! A reopen is never given an empty id: an id the board does not know yet (codex, opencode) reopens nothing, because a
//! bare `resume` or `--continue` would pick a conversation of its own choosing, and that may be another task's.
use super::kinds::{fill, kind};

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
/// The launch line that reopens `session`: the kind's resume arguments placed where start.rs places them (after its lead),
/// the rest of the launch as it was, and no other session flag. None when the kind cannot be reopened by id or the id is
/// not known yet.
pub fn reopen_line(name: &str, args: &[String], session: &str) -> Option<Vec<String>> {
    let k = kind(name)?;
    if session.is_empty() || k.resume.is_empty() { return None; }
    let mut out = without_session(name, args);
    let at = k.lead.len().min(out.len());
    out.splice(at..at, fill(k.resume, session));
    Some(out)
}
