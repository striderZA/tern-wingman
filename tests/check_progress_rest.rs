//! How long a full run of a check takes is the lower middle of the last few runs of the same command (store/check_runs.rs).
use crate::common;
use common::*;
use tw_flow::store::check_runs::{note_check_run, usual_check};

const MIN: i64 = 60000;

#[test]
fn how_long_a_full_run_takes_is_the_lower_middle_of_the_last_few() {
    let w = world();
    note_check_run(&w.root, "the check", 4 * MIN);
    note_check_run(&w.root, "the check", 3 * MIN);
    assert_eq!(usual_check(&w.root, "the check"), 3 * MIN, "the middle of 4m and 3m: the lower of two");
    note_check_run(&w.root, "the check", 0); // nothing timed: not a run
    assert_eq!(usual_check(&w.root, "the check"), 3 * MIN);
    assert_eq!(usual_check(&w.root, " the check \n"), 3 * MIN, "the same command, its spaces aside");
}
