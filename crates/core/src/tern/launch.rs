//! How a task's agent is started in its tab: the launcher's `exec` form. The board writes what to run (program, arguments,
//! the task's environment, the session it names) to `<data>/launch/<name>.json`, and the tab runs `tern-wingman exec
//! <name>`, which reads it and starts the program once. Nothing about the task is on the command line (so Tern's own
//! `--resume <session>` can be appended to it when Tern restores the pane), and the pane's environment is the task's, not
//! the daemon's. The spec belongs to the task: only a name the board wrote is run, with what the board wrote.
use crate::json::*;
use crate::store::files::{bin, data_dir, read_obj, write_private};
use std::path::PathBuf;

/// What is to run: `program args…` with `env` added, in `cwd`; `session` is the omp session this launch names (or
/// resumes), which a later restore must name too (exec.rs in flow).
pub struct Spec { pub name: String, pub program: String, pub args: Vec<String>, pub env: Vec<(String, String)>, pub cwd: String, pub session: String }

/// A name that cannot leave the launch folder: letters, digits, `-` and `_`.
pub fn name_ok(name: &str) -> bool { !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') }
fn dir() -> PathBuf { data_dir().join("launch") }
pub fn spec_file(name: &str) -> PathBuf { dir().join(format!("{name}.json")) }

pub fn write_spec(s: &Spec) -> Result<(), String> {
    if !name_ok(&s.name) { return Err(format!("`{}` is not a name the board gives an agent", s.name)); }
    let env: Obj = s.env.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
    let v = json!({ "name": s.name, "program": s.program, "args": s.args, "env": env, "cwd": s.cwd, "session": s.session });
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    write_private(&spec_file(&s.name), v.to_string().as_bytes()).map_err(|e| e.msg)
}
pub fn read_spec(name: &str) -> Option<Spec> {
    if !name_ok(name) { return None; }
    let o = read_obj(&spec_file(name))?;
    if o.s("name") != name || o.s("program").is_empty() { return None; }
    Some(Spec { name: name.into(), program: o.t("program"), args: strings(o.at("args")), env: o.o("env").map(|e| e.iter().map(|(k, v)| (k.clone(), text(v))).collect()).unwrap_or_default(), cwd: o.t("cwd"), session: o.t("session") })
}
/// What a tab runs to start the agent `name`: the launcher's own `exec`, with nothing of the task on the line.
/// The board's home is on the line: the tab (and Tern's restore of it) runs with the daemon's environment, not serve's.
pub fn argv(name: &str) -> Vec<String> { vec![bin().display().to_string(), "exec".into(), "--home".into(), crate::store::files::absolute(&crate::store::files::home_dir()).display().to_string(), name.into()] }
pub fn relink_file(name: &str) -> PathBuf { dir().join(format!("{name}.relink")) }
/// The same as the line a shell reads: a word that needs it is quoted (a PowerShell line calls a quoted program with `&`).
pub fn command_line(argv: &[String]) -> String {
    let shell = crate::util::pane_shell();
    let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./\\-".contains(c) && !(c == '\\' && shell == crate::util::Shell::Posix));
    let words: Vec<String> = argv.iter().map(|a| if plain(a) { a.clone() } else { crate::util::shell_word(a, shell) }).collect();
    let call = shell == crate::util::Shell::PowerShell && argv.first().is_some_and(|a| !plain(a));
    format!("{}{}", if call { "& " } else { "" }, words.join(" "))
}
