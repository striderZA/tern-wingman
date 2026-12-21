//! The text of a saved conversation: what was said to the program and what it said back, oldest first. Only words. A
//! program with no reader here answers None (kinds.rs `reads_turn`): omp has none in the seed.
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Said { pub you: bool, pub text: String, pub at: i64 }
/// Whether a program's conversation can be read for its text: none in the seed.
pub fn can_read_talk(_kind: &str) -> bool { false }
/// The end of a conversation's text: the last `keep` things said, or None where nothing can be read. Never fails.
pub fn talk_of(_kind: &str, _file: Option<&Path>, _session: &str, _cwd: &Path, _keep: usize) -> Option<Vec<Said>> { None }
