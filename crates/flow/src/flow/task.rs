//! A task's own places and its Tern: the closing note, the review folder, whether an agent is on it. What an agent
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
/// How far a file's time may lag the clock that stamps `armedAt` (ms). Linux stamps file times from a coarse clock that
/// can trail the real time by a few ms, so a note written just after a turn was armed can carry an earlier time.
const FILE_CLOCK_LAG_MS: f64 = 10.0;
/// Whether a closing note with the file time `mtime` (ms) was written after its turn was armed at `armed` (ms). The
/// note the board already handled is told apart by `handled.note`, so the lag cannot let an old note through.
pub fn note_after_arm(mtime: f64, armed: f64) -> bool { mtime + FILE_CLOCK_LAG_MS > armed }
/// A task that was cleaned up leaves no note behind.
pub fn clear_notes(t: &Obj) {
    let mut files = vec![note_file(t), review_dir(t)];
    for f in files { let _ = std::fs::remove_dir_all(&f); let _ = std::fs::remove_file(&f); }
}
pub fn is_agent_task(t: &Obj) -> bool { t.at("link").b("pane") }
/// The Tern session a task's agents live in.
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

#[cfg(test)]
mod tests {
    use super::*;
    /// A note written just after its turn was armed can carry a file time a few ms earlier (a coarse file clock): it still
    /// counts as this turn's. An old note, a turn ago, does not.
    #[test]
    fn a_note_whose_file_time_trails_the_arming_by_a_few_ms_is_this_turns() {
        let file = std::env::temp_dir().join(format!("tw-note-after-arm-{}.md", std::process::id()));
        std::fs::write(&file, "Nothing to change.\n").unwrap();
        let armed = 1_798_296_570_255.0_f64;
        let f = std::fs::File::options().write(true).open(&file).unwrap();
        f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis((armed - 2.0) as u64)).unwrap();
        drop(f);
        let (mtime, _) = stat_of(&file).unwrap();
        std::fs::remove_file(&file).ok();
        assert!(note_after_arm(mtime, armed), "mtime {mtime} armed {armed}");
        assert!(!note_after_arm(armed - 60_000.0, armed));
    }
}
