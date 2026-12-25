//! How a task's agent is started in its tab. The board writes what to run (program, arguments, the task's environment, the
//! session it names) to `<data>/launch/<name>.json` (and `<session>.json`), and the tab runs the program and arguments
//! themselves, so Tern knows it for omp and runs the same line again after a restart (omp reopens the session its
//! `--session-id` names; when Tern holds a session handle and adds `--resume`, the plugin's `reopen` filter takes
//! `--session-id` off, the two cannot be combined). The pane's environment is the task's: the plugin
//! sets it from the launch of the session as the tab spawns (the `spawn` filter), also on a restart.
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
    let env: Obj = s.env.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
    let v = json!({ "name": s.name, "program": s.program, "args": s.args, "env": env, "cwd": s.cwd, "session": s.session });
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    write_private(&spec_file(&s.name), v.to_string().as_bytes()).map_err(|e| e.msg)?;
    // Told by the session too: the plugin gives a tab its environment when it starts (spawn filter), and after a restart
    // the only thing it is told of the pane is the session Tern opens again.
    if !s.session.is_empty() && name_ok(&s.session) { write_private(&session_file(&s.session), v.to_string().as_bytes()).map_err(|e| e.msg)?; }
    Ok(())
}
/// Records the session a launch's program named only after it started (codex and opencode name theirs on the first turn).
/// The launch must hold no session yet, the id must not be held by another launch (its session file), and the launch's
/// arguments become the kind's reopen line for that id, so a restore names it once. Nothing is written on a refusal.
pub fn learn_session(name: &str, id: &str) -> Result<(), String> {
    let mut s = read_spec(name).ok_or_else(|| format!("no launch named `{name}`"))?;
    if !s.session.is_empty() { return Err(format!("`{name}` already names session {}", s.session)); }
    if !name_ok(id) { return Err(format!("`{id}` is not a session id the board can record")); }
    if session_file(id).exists() { return Err(format!("session {id} is already held by another launch")); }
    let kind = crate::agents::kinds::kind_named(&s.program).map(|k| k.name).ok_or_else(|| format!("{} is not an agent kind", s.program))?;
    s.args = crate::agents::session::reopen_line(kind, &s.args, id).ok_or_else(|| format!("{} cannot be reopened by session id as launched", s.program))?;
    s.session = id.into();
    let started = started_of(name);
    write_spec(&s)?;
    if let Some(at) = started { mark_started(name, at)?; }
    Ok(())
}
/// The time (ms since the epoch) now, as a launch's start is recorded.
pub fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
/// Records when a launch was started, so the session it makes is told apart from the sessions made before it.
pub fn mark_started(name: &str, at: i64) -> Result<(), String> {
    if !name_ok(name) { return Err(format!("`{name}` is not a name the board gives an agent")); }
    let mut o = read_obj(&spec_file(name)).ok_or_else(|| format!("no launch named `{name}`"))?;
    o.insert("started".into(), json!(at));
    write_private(&spec_file(name), Value::Object(o).to_string().as_bytes()).map_err(|e| e.msg)
}
/// When a launch was started (ms since the epoch), if it was recorded.
pub fn started_of(name: &str) -> Option<i64> { read_obj(&spec_file(name))?.get("started")?.as_i64() }
/// The launch a tab's pane runs, recorded when the tab opens (`pane.<pane>.json`): the plugin finds it on a restart by the
/// pane, which Tern keeps when it starts the pane again, since an OpenCode line names no session until it has learned one.
fn pane_file(pane: &str) -> PathBuf { dir().join(format!("pane.{pane}.json")) }
pub fn bind_pane(pane: &str, name: &str) -> Result<(), String> {
    if !name_ok(name) || !pane.chars().all(|c| c.is_ascii_digit()) || pane.is_empty() { return Err(format!("`{pane}` is not a pane the board can bind")); }
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    write_private(&pane_file(pane), json!({ "name": name }).to_string().as_bytes()).map_err(|e| e.msg)
}
/// The launch name a pane was bound to, if any.
pub fn name_of_pane(pane: &str) -> Option<String> { read_obj(&pane_file(pane))?.get("name")?.as_str().map(String::from) }
/// Learns an OpenCode launch's session from OpenCode's own listing (`session list --format json`): the one session that
/// was created in the launch's folder after it started and that no other launch holds (session.rs). Nothing is recorded
/// when the listing does not give exactly one.
pub fn learn_opencode(name: &str, listing: &str) -> Result<String, String> {
    let s = read_spec(name).ok_or_else(|| format!("no launch named `{name}`"))?;
    let started = started_of(name).ok_or_else(|| format!("`{name}` has no start time"))?;
    let id = crate::agents::session::opencode_session_of(listing, &s.cwd, started, &|id| session_file(id).exists())?;
    learn_session(name, &id)?;
    Ok(id)
}
thread_local! { static FAKE_LISTING: std::cell::RefCell<Option<Result<String, String>>> = const { std::cell::RefCell::new(None) }; }
/// A stand-in for OpenCode's listing (tests): what `session list` answers, so no OpenCode is run.
pub fn set_listing(f: Option<Result<String, String>>) { FAKE_LISTING.with(|x| *x.borrow_mut() = f); }
/// Runs OpenCode's listing of its sessions (`session list --format json`) under the board's own environment, as the tab's
/// OpenCode reads it.
pub fn opencode_listing() -> Result<String, String> {
    if let Some(f) = FAKE_LISTING.with(|x| x.borrow().clone()) { return f; }
    use std::io::Read;
    let mut child = std::process::Command::new(crate::agents::kinds::program("opencode")).args(["session", "list", "--format", "json"])
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn()
        .map_err(|e| format!("opencode did not start ({e})"))?;
    let mut out = child.stdout.take().ok_or("opencode's output is not piped")?;
    let reader = std::thread::spawn(move || { let mut s = String::new(); let _ = out.read_to_string(&mut s); s });
    // Bounded: a listing that does not end in time is killed and learns nothing (the next working state asks again).
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break status,
            None if std::time::Instant::now() >= until => { let _ = child.kill(); let _ = child.wait(); return Err("opencode's session list did not finish in 10 s".into()); }
            None => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    };
    let text = reader.join().map_err(|_| "opencode's output was lost".to_string())?;
    if !status.success() { return Err(format!("opencode session list failed ({status})")); }
    Ok(text)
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
/// The same as the line a shell reads: a word that needs it is quoted (a PowerShell line calls a quoted program with `&`).
pub fn command_line(argv: &[String]) -> String {
    let shell = crate::util::pane_shell();
    let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./\\-".contains(c) && !(c == '\\' && shell == crate::util::Shell::Posix));
    let words: Vec<String> = argv.iter().map(|a| if plain(a) { a.clone() } else { crate::util::shell_word(a, shell) }).collect();
    let call = shell == crate::util::Shell::PowerShell && argv.first().is_some_and(|a| !plain(a));
    format!("{}{}", if call { "& " } else { "" }, words.join(" "))
}
/// Forgets a pane's launch record once its agent has ended or its pane closed, so a later pane Tern gives the same number
/// is never handed this launch's session.
pub fn unbind_pane(pane: &str) { if pane.chars().all(|c| c.is_ascii_digit()) && !pane.is_empty() { let _ = std::fs::remove_file(pane_file(pane)); } }
