//! The rare tab with no window to ask: the Tern command line (`tern new tab`, `tern focus`, `tern close`). One call takes
//! about a second on Windows (the binary starts each time), so the plugin's window is always asked first (ops.rs asks
//! here only when no window answered). The command is `TERN_WINGMAN_TERN`, else `tern`.
use super::cli::{err, TernRes};
use crate::json::*;
use std::process::{Command, Stdio};

/// The command to run. Under `TERN_WINGMAN_TESTING` the real `tern` is refused: a CLI run binds to the user's own daemon
/// (`TERN_PANE_SOCKET`) and could open a tab in their session, so a test names a stub (`TERN_WINGMAN_TERN`) or fails.
fn tern() -> TernRes<String> {
    match std::env::var("TERN_WINGMAN_TERN").ok().filter(|s| !s.is_empty()) {
        Some(t) => Ok(t),
        None if std::env::var("TERN_WINGMAN_TESTING").as_deref() == Ok("1") => Err(err("refused", "the real `tern` is never run under TERN_WINGMAN_TESTING: set TERN_WINGMAN_TERN to a stub")),
        None => Ok("tern".into()),
    }
}
fn run(args: &[String]) -> TernRes<String> {
    let child = Command::new(tern()?).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| err("tern_missing", format!("the Tern command line could not start: {e}")))?;
    let ran = crate::proc::wait_with_timeout(child, 20000).map_err(|e| err("tern_cli", e.message))?;
    if ran.status != 0 { return Err(err("tern_cli", format!("`tern {}` failed: {}", args.join(" "), ran.stderr.trim()))); }
    Ok(ran.stdout)
}
/// The pane number in what `--json` printed: the first of the usual names that holds one.
fn pane_in(v: &Value) -> Option<String> {
    for k in ["pane", "pane_id", "block", "id"] { let t = v.t(k); if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) { return Some(t); } }
    v.as_object()?.values().find_map(|c| if c.is_object() { pane_in(c) } else { None })
}
/// A layout request as the plugin's host would have been asked it.
pub fn layout(op: &str, params: &Value) -> TernRes<Value> {
    match op {
        "layout.tab" => {
            let mut a: Vec<String> = vec!["new".into(), "tab".into(), "--json".into()];
            if !params.s("cwd").is_empty() { a.extend(["--cwd".into(), params.t("cwd")]); }
            a.push("--".into());
            a.extend(strings(params.at("argv")));
            let out = run(&a)?;
            let v: Value = serde_json::from_str(&out).map_err(|_| err("tern_cli", format!("`tern new tab` said: {}", out.trim())))?;
            pane_in(&v).map(|p| json!({ "pane": p })).ok_or_else(|| err("tern_cli", "`tern new tab` named no pane"))
        }
        "layout.focus" | "layout.close" => { run(&[op.trim_start_matches("layout.").into(), params.t("pane")])?; Ok(json!({})) }
        other => Err(err("unsupported_op", format!("{other} needs a window: none answered"))),
    }
}
