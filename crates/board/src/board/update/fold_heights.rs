//! The lines the list's rows take while it is folded to its room: folding lays the list out again and again, fewer rows
//! each time. A row takes one line: the view that wraps long titles is not in this crate, so no row is measured taller.
use crate::board::state::Row;

/// The lines of one fold's rows.
#[derive(Default)]
pub struct Heights;
impl Heights {
    /// The lines `rows` take in the list. An automation's are not counted: no task gives way for one.
    pub fn lines(&self, rows: &[Row]) -> usize { rows.iter().map(|r| if matches!(r, Row::Auto(_)) { 0 } else { 1 }).sum() }
}
