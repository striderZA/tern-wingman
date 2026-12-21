//! The prompts a saved conversation holds, for a program that has a reader (kinds.rs `reads_turn`). None in the seed:
//! omp has no reader here.
use std::path::Path;

/// None when nothing can be said: a program with no reader (every program in the seed).
pub fn prompts_of(_kind: &str, _file: Option<&Path>) -> Option<Vec<(i64, String)>> { None }
