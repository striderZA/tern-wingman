//! A board kept in its own folder (a plain folder, not a worktree): the agent's command names that board, and the board
//! environment carries the board's home folder, however the folder was set.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::json::*;

#[test]
fn a_board_kept_in_its_own_folder_its_agent_command_names_that_board_and_its_environment_carries_its_home() {
    let w = world_with(Opts { repo: false, ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let id = w.add("Plain folder");
    delegate(&id);
    settle(&id);
    let cmd = tw_flow::flow::send::shim();
    assert!(tw_flow::delegate::rules::rules(&task(&id)).contains(&format!("{} report ", cmd.display())));
    // A home folder set by the environment, not by the board's own folder, is carried in the board's environment.
    let other = w.base.join("other-home");
    unsafe { std::env::set_var("TERN_WINGMAN_HOME", &other) }
    let got = tw_flow::store::files::board_env();
    unsafe { std::env::set_var("TERN_WINGMAN_HOME", w.base.join("sw")) }
    assert!(got.contains(&("TERN_WINGMAN_HOME".to_string(), other.display().to_string())), "{got:?}");
}
