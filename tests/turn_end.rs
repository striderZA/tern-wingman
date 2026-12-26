//! A turn's end that stops short of a finish: a turn with no closing note is held for you ("nosummary") until finish
//! anyway runs the pipeline on what is in the folder; and a closing note that ends in a question waits for you, and
//! your reply carries on with the next turn. Both are judged from the agent's screen and its closing note, with no hook.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::actions::{finish_line, talk};
use tw_flow::json::*;

#[test]
fn a_turn_with_no_closing_note_is_held_and_finish_anyway_runs_the_pipeline() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "x.txt": "x\n" }, "note": null, "screen": "I ran out of context\n> " }] }));
    let id = w.add("No note");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "nosummary");
    assert!(t.s("msg").contains("ran out of context"), "{}", t.s("msg"));
    assert_eq!(git(std::path::Path::new(t.s("worktree")), &["status", "--porcelain"]).trim(), "?? x.txt");
    assert_eq!(row(&id).s("state"), "error");
    finish_line::finish_anyway(&id).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval");
    assert_eq!(git(std::path::Path::new(t.s("worktree")), &["status", "--porcelain"]), "");
}

#[test]
fn a_closing_note_that_ends_in_a_question_waits_for_you_and_the_reply_carries_on() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "note": "I need a decision.\nRed or blue?" }, { "files": { "c.txt": "blue\n" }, "commit": "blue", "note": "Went with blue." }] }));
    let id = w.add("Pick a colour");
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("kind"), t.s("msg")), ("asks", "question", "Red or blue?"));
    assert_eq!(row(&id).s("kind"), "question");
    assert_eq!(talk::tell(&id, "Blue.", false).unwrap().msg, "Sent to the agent");
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval");
    assert_eq!(t.s("summary"), "Went with blue.");
}

#[test]
fn a_closing_note_whose_file_time_trails_its_turns_arming_by_a_few_ms_is_still_this_turns() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1.", "noteFileTimeBeforeArm": true }] }));
    let id = w.add("Clock");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(t.s("summary"), "Did v1.");
}
