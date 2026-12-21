//! How the program is started and found again: the conversation id it is given, the standing rules, and the args of
//! its model, effort and resume. One match per question at most; the program's facts are in kinds/omp.rs. The board has
//! no turn-end hook and no conversation reader for omp, so the readers below answer None for it.
use super::kinds::fill;

use crate::util::uuid;
use std::fs;
use std::path::{Path, PathBuf};
use crate::err::Res;

/// A conversation id of the board's own choosing, where the program takes one (kinds.rs `session`).
pub fn new_session(kind: &str) -> Option<String> { super::kinds::kind(kind).filter(|a| !a.session.is_empty()).map(|_| uuid()) }
/// The arguments that start a new conversation: the id the board chose for it, and the program's own "a new one".
pub fn session_args(kind: &str, id: &str) -> Vec<String> { super::kinds::kind(kind).map(|a| if id.is_empty() { vec![] } else { fill(a.session, id) }).unwrap_or_default() }
pub fn fresh_args(kind: &str) -> Vec<String> { super::kinds::kind(kind).map(|a| fill(a.fresh, "")).unwrap_or_default() }
/// Launch arguments that keep the rules in force for the whole session. A program reads them from a file (kinds.rs
/// `standing`): a launch argument that holds line breaks is refused.
pub fn standing(kind: &str, text: &str, dir: &Path) -> Res<Vec<String>> {
    let Some(a) = super::kinds::kind(kind).filter(|a| !a.standing.is_empty()) else { return Ok(vec![]) };
    let f = dir.join("rules.md");
    fs::write(&f, text)?;
    Ok(fill(a.standing, &f.display().to_string()))
}
pub fn has_standing(kind: &str) -> bool { super::kinds::kind(kind).map(|a| !a.standing.is_empty()).unwrap_or(false) }
/// Where a conversation is saved: None for a program with no conversation reader (kinds.rs `reads_turn`).
pub fn transcript(_kind: &str, _session: &str, _cwd: &Path) -> Option<PathBuf> { None }
/// The conversation the program started since a time in a folder: None for a program with no reader.
pub fn latest_session(_kind: &str, _cwd: &Path, _since: i64, _was: Option<&Path>) -> Option<String> { None }
/// A conversation found by the text its first prompt holds: None for a program with no reader.
pub fn find_session(kind: &str, cwd: &Path, since: i64, needle: &str) -> Option<String> { find_session_but(kind, cwd, since, needle, "") }
/// The same, leaving out a conversation already known to be another's (`but`).
pub fn find_session_but(_kind: &str, _cwd: &Path, _since: i64, _needle: &str, _but: &str) -> Option<String> { None }
pub fn resume_args(kind: &str, id: &str) -> Vec<String> { super::kinds::kind(kind).map(|a| fill(a.resume, id)).unwrap_or_default() }
pub fn model_args(kind: &str, m: &str) -> Vec<String> { super::kinds::kind(kind).map(|a| fill(a.model, m)).unwrap_or_default() }
pub fn effort_args(kind: &str, e: &str) -> Vec<String> { super::kinds::kind(kind).map(|a| fill(a.effort, e)).unwrap_or_default() }
/// A turn-end hook's call back into the board, for a program that has one (`has_hook`).
pub struct Hook { pub shim: String, pub id: String, pub role: String, pub token: String, pub round: i64, pub dir: PathBuf }
/// Whether the program has a turn-end hook the board can pass at launch: none in the seed (kinds/omp.rs).
pub fn has_hook(_kind: &str) -> bool { false }
/// Launch arguments that make the program call `turn-ended` at every turn end: none, as `has_hook` is false.
pub fn hook_args(_kind: &str, _h: &Hook) -> Res<Option<Vec<String>>> { Ok(None) }
