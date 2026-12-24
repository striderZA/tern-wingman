//! The launcher's `exec`: `tern-wingman exec <name> [flags Tern adds]`, what a task's tab runs. It reads the launch the
//! board wrote for `<name>` (core/tern/launch.rs), gives the program the task's environment and starts it once.
//! When Tern restores the pane after a restart it runs the same line again with `--resume <session file>` added: that
//! is the same agent coming back, not a new one. The session file must be the one the launch named, and the board's pane
//! is bound to the restored pane (`pane.relink`), so nothing starts a second agent for the task.
use crate::json::*;
use crate::tern::launch::{read_spec, Spec};

/// What to run, decided from the launch and the flags Tern appended.
#[derive(Debug, PartialEq)]
pub struct Plan { pub program: String, pub args: Vec<String>, pub relink: bool }

const RESTORE: [&str; 3] = ["--resume", "--restore", "--fork"];
/// The program's arguments: the launch's own on a first run; on a restore the launch's without its session flags, then
/// Tern's (omp, whose restore flag Tern adds), or for another kind the kind's own reopen line (agents/session.rs), which
/// names the session once. A restore of another session (or a fork) is refused.
pub fn plan(spec: &Spec, extra: &[String]) -> Result<Plan, String> {
    let Some(at) = extra.iter().position(|a| RESTORE.contains(&a.as_str())) else {
        return Ok(Plan { program: spec.program.clone(), args: spec.args.iter().cloned().chain(extra.iter().cloned()).collect(), relink: false });
    };
    if extra[at] == "--fork" { return Err("a fork is not the task's agent: nothing was started".into()); }
    let session = extra.get(at + 1).cloned().unwrap_or_default();
    let kind = crate::agents::kinds::kind_named(&spec.program).map(|k| k.name).unwrap_or("omp");
    // A kind that reopens by its session id gets its own line, and must name exactly the session the launch holds: a
    // substring, a prefix (an ACP handle `agent:session`) or another id is some other conversation. omp, and a program
    // that is no kind, keep the launch's session flags out and Tern's flag in, as before.
    if kind == "omp" {
        if spec.session.is_empty() || !session.contains(&spec.session) { return Err(format!("Tern restores `{}`, which is not session {} of {}: nothing was started", if session.is_empty() { "?" } else { &session }, spec.session, spec.name)); }
        let args = crate::agents::session::without_session(kind, &spec.args).into_iter().chain(extra.iter().cloned()).collect();
        return Ok(Plan { program: spec.program.clone(), args, relink: true });
    }
    // Tern names an ACP chat's session as `<agent>:<session>` (tern acp --resume), a bare id otherwise. Only the launch's
    // own kind may prefix it: another agent's handle, or a substring, names another conversation.
    let named = session == spec.session || session.strip_prefix(kind).and_then(|r| r.strip_prefix(':')) == Some(spec.session.as_str());
    if spec.session.is_empty() || !named { return Err(format!("Tern restores `{}`, which is not session {} of {}: nothing was started", if session.is_empty() { "?" } else { &session }, spec.session, spec.name)); }
    let Some(args) = crate::agents::session::reopen_line(kind, &spec.args, &spec.session) else {
        return Err(format!("{} cannot be reopened by session id as launched: nothing was started", spec.program));
    };
    Ok(Plan { program: spec.program.clone(), args, relink: true })
}
/// `exec [--home <dir>] <name> [flags Tern adds]`: the home is the board's, which the tab's own environment need not name.
pub fn run(args: &[String]) -> i32 {
    let mut a = args;
    if a.first().map(String::as_str) == Some("--home") && a.len() >= 3 { unsafe { std::env::set_var("TERN_WINGMAN_HOME", &a[1]) }; a = &a[2..]; }
    match a.split_first() { Some((name, extra)) => exec_main(name, extra), None => 2 }
}
pub fn exec_main(name: &str, extra: &[String]) -> i32 {
    let Some(spec) = read_spec(name) else { eprintln!("tern-wingman: no launch named `{name}` was written by the board"); return 2 };
    let plan = match plan(&spec, extra) { Ok(p) => p, Err(e) => { eprintln!("tern-wingman: {e}"); return 2 } };
    if plan.relink {
        // The restored pane is this one. serve may not be up yet (the daemon starts it before panes come back, but not always first).
        let real = std::env::var("TERN_PANE").unwrap_or_default();
        // Not lost if serve is not up: the pane is written down for serve to apply when it is (core/tern/ops.rs apply_relinks).
        if !real.is_empty() && crate::tern::cli::call("pane.relink", &[], &json!({ "name": name, "real": real }).to_string()).is_err() {
            let _ = std::fs::create_dir_all(crate::tern::launch::relink_file(name).parent().unwrap_or(std::path::Path::new(".")));
            let _ = std::fs::write(crate::tern::launch::relink_file(name), &real);
        }
    }
    let mut c = std::process::Command::new(&plan.program);
    c.args(&plan.args).envs(spec.env.iter().map(|(k, v)| (k, v))).env("TERN_WINGMAN_AGENT", name);
    if std::path::Path::new(&spec.cwd).is_dir() { c.current_dir(&spec.cwd); }
    match c.status() { Ok(s) => s.code().unwrap_or(1), Err(e) => { eprintln!("tern-wingman: could not start {}: {e}", plan.program); 127 } }
}
