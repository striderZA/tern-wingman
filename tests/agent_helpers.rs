//! An agent on a task may use its program's own helpers (subagents, skills that use them), as it would outside the
//! board (HP-53): its start line limits no tool, and the rules it is given name helpers as allowed and forbid only
//! handing the work on to another task or agent on the board.
use crate::common;
use common::*;

#[test]
fn the_rules_allow_helpers_and_forbid_only_handing_the_work_on_on_the_board() {
    let r = tw_flow::delegate::rules::OWN_WORK_RULE;
    assert!(r.contains("subagents") && r.contains("skills that use them") && r.contains("yours to use"), "{r}");
    assert!(r.contains("whenever the task or a skill asks for them"), "{r}");
    assert!(r.contains("another task or agent on the work board"), "{r}");
    // Told "never hand it to anyone else" or to do it all themselves, a program refused subagents outright.
    let w = world();
    let id = w.add("Any task");
    let all = tw_flow::delegate::rules::rules(&task(&id));
    for never in ["anyone else", "work yourself", "Never delegate", "on your own"] { assert!(!all.contains(never), "{never}: {all}"); }
}
