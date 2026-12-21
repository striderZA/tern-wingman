//! A task's own places and its herdr: the closing note, the review folder, whether an agent is on it. What an agent
//! writes for the board goes in the task's own folder inside the board's data folder, never into the folder it works
//! in (docs/home-folder.md). `as`: the chosen attempt of several is the task from then on, and its agent still writes
//! where it was told to when it started as that attempt.
use crate::tern::Tern;
use crate::json::*;
use crate::store::files::dir_of;
use crate::store::repos::cwd_of;
use std::path::PathBuf;

pub fn note_file(t: &Obj) -> PathBuf { dir_of(if t.b("as") { t.s("as") } else { t.s("id") }).join("closing-note.md") }
pub fn review_dir(t: &Obj) -> PathBuf { dir_of(t.s("id")).join("review") }
/// The board's folder in the folder an agent works in: only the files sent with words go there.
pub const RULE_DIR: &str = ".tern-wingman";
fn stat_of(file: &PathBuf) -> Option<(f64, String)> {
    let m = std::fs::metadata(file).ok()?;
    let mtime = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64() * 1000.0;
    Some((mtime, std::fs::read_to_string(file).ok()?.trim().to_string()))
}
/// The closing note of a task: its file's time and text.
pub fn note_stat(t: &Obj) -> Option<(f64, String)> { stat_of(&note_file(t)) }
/// A task that was cleaned up leaves no note behind.
pub fn clear_notes(t: &Obj) {
    let mut files = vec![note_file(t), review_dir(t)];
    for f in files { let _ = std::fs::remove_dir_all(&f); let _ = std::fs::remove_file(&f); }
}
pub fn is_agent_task(t: &Obj) -> bool { t.at("link").b("pane") }
/// The herdr session a task's agents live in.
pub fn h(t: &Obj) -> Tern { Tern::new(t.at("link").so("socket").map(String::from)) }
/// A task with an agent on it: the check the commands that talk to its agent make first.
pub fn assert_agent(t: &crate::json::Obj) -> crate::err::Res<()> {
    use crate::tern::cli::{connected, current_session, same_session};
    if !is_agent_task(t) { crate::fail!("No agent has been on {} yet. Delegate it first.", t.s("id")); }
    let there = t.at("link").s("socket");
    if !same_session(there, &current_session()) { crate::fail!("{} lives in Tern session {}. Open the board there.", t.s("id"), there); }
    if !connected() { crate::fail!("Tern is not running."); }
    Ok(())
}
/// The agent in a task's pane as the Tern layer sees it: `gone` when the pane is, else its `status` (null: no agent).
pub fn live_of(t: &Obj) -> Value {
    let pane = t.at("link").s("pane");
    let api = h(t);
    if pane.is_empty() || api.pane_get(pane).is_none() { return json!({ "gone": true }); }
    let status = api.agent_get(pane).ok().flatten().map(|a| a.at("agent_status").clone()).unwrap_or(Value::Null);
    json!({ "gone": false, "status": status })
}
