//! The tokens a saved conversation has used so far. A program with no counter here answers None (kinds.rs `tokens`):
//! omp has none in the seed.
use crate::json::*;
use std::path::Path;

/// The counter's reading of a conversation file, given the reading before it. None for a program with no counter.
pub fn tokens(_kind: &str, _file: &Path, _state: &Value) -> Option<Value> { None }
