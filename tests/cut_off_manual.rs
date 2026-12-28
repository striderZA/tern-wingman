//! A turn cut off by a restart when a tool side effect is unknown: the board must not auto-continue and repeat the
//! interrupted tool. It leaves the task visibly waiting for manual resume, while a safe unfinished turn (no tool call
//! in flight) still continues once as before.
use crate::common::*;
use serde_json::{json, Value};
use tw_flow::json::*;

fn append(file: &std::path::Path, v: Value) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().append(true).open(file).unwrap();
    writeln!(f, "{v}").unwrap();
}
fn transcript_of(id: &str) -> std::path::PathBuf {
    let t = task(id);
    tw_flow::agents::adapter::transcript("omp", &t.t("session"), &tw_flow::store::repos::cwd_of(&t)).expect("the session file exists")
}
fn activation(file: &std::path::Path) { append(file, json!({ "type": "custom", "customType": "session_activation" })); }
/// Put the restored agent at its prompt without waking the hook (the adapter's state after Tern restores a pane).
fn rest_agent(w: &World, pane: &str) {
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!("idle"); } } });
}

#[test]
fn a_restored_turn_with_an_aborted_tool_is_left_for_manual_resume_without_another_prompt() {
    let w = world();
    w.script(json!({ "worker": [{ "ends": { "stopReason": "toolUse" }, "status": "working" }], "reviewer": [{ "status": "working" }] }));
    let id = w.add("Restored mid tool");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    let pane = t.at("link").t("pane");
    rest_agent(&w, &pane);
    let file = transcript_of(&id);
    // Tern's restored omp writes the interrupted tool as aborted, then the assistant aborts, then the new activation.
    append(&file, json!({ "type": "message", "id": "ab1", "message": { "role": "toolResult", "isError": true, "content": [{ "type": "text", "text": "[aborted]" }] } }));
    append(&file, json!({ "type": "message", "id": "ab2", "message": { "role": "assistant", "content": [], "stopReason": "aborted" } }));
    activation(&file);
    let now = tw_flow::clock::now();
    tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&task(&id)), now);
    tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&task(&id)), now + 21_000);
    let t = task(&id);
    assert_eq!(prompts(&w, &pane).len(), 1, "no automatic continuation may repeat the aborted tool");
    assert_eq!((t.s("stage"), t.s("kind")), ("asks", "question"));
    assert!(t.s("msg").contains("restored after a restart") && t.s("msg").contains("reply to continue"), "{}", t.s("msg"));
    let r = row(&id);
    assert_eq!((r.s("state"), r.s("kind")), ("blocked", "question"));
    assert_eq!(r.s("note"), t.s("msg"));
    // Ticking again does not send anything later either; the task stays visibly for the human.
    tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&task(&id)), now + 60_000);
    assert_eq!((prompts(&w, &pane).len(), task(&id).s("stage")), (1, "asks".into()));
}

#[test]
fn a_restored_turn_with_a_tool_call_still_in_flight_is_not_continued_by_the_board() {
    let w = world();
    w.script(json!({ "worker": [{ "ends": { "stopReason": "toolUse" }, "status": "working" }], "reviewer": [{ "status": "working" }] }));
    let id = w.add("Restored in flight");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    let pane = t.at("link").t("pane");
    rest_agent(&w, &pane);
    let file = transcript_of(&id);
    // A hard kill without omp's own abort: the last message is the assistant toolUse and a new process opened the session.
    activation(&file);
    let now = tw_flow::clock::now();
    tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&task(&id)), now);
    tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&task(&id)), now + 21_000);
    let t = task(&id);
    assert_eq!(prompts(&w, &pane).len(), 1, "no automatic continuation with a tool in flight");
    assert_eq!(t.s("stage"), "asks");
    assert!(t.s("msg").contains("tool call") && t.s("msg").contains("reply to continue"), "{}", t.s("msg"));
}

#[test]
fn a_restored_turn_that_only_took_its_prompt_is_still_continued_once() {
    let w = world();
    w.patch(|s| s["saves"] = json!(true)); // omp saves the prompt it took, before any assistant entry
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }], "reviewer": [{ "status": "working" }] }));
    let id = w.add("Restored before reply");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    let pane = t.at("link").t("pane");
    rest_agent(&w, &pane);
    let file = transcript_of(&id);
    activation(&file);
    let now = tw_flow::clock::now();
    tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&task(&id)), now);
    tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&task(&id)), now + 21_000);
    let p = prompts(&w, &pane);
    assert_eq!(p.len(), 2, "one automatic continuation");
    assert!(p[1].contains(tw_flow::finish::cut_off::WORDS), "{}", p[1]);
    assert_eq!(task(&id).s("stage"), "working");
    // The words are the next message after the activation, so it is said once only.
    tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&task(&id)), now + 60_000);
    assert_eq!(prompts(&w, &pane).len(), 2);
}
