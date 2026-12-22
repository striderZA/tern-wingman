//! A model the agent's program refuses at a turn's end (an error that names the model as unusable): the program again on
//! its own default model, once, and said so; else the reason in plain words and the next step, and retry takes the name
//! you give it. The model names and the sign-in lists of Codex are its own (not ported); the refusal is read the same way
//! for every kind. The error is omp's: an assistant entry of its session file (tests/common/script.rs, `ends`).
use crate::common;
use common::*;
use serde_json::{json, Value};
use tw_flow::agents::model_refused::{read, Refused};
use tw_flow::json::*;
use tw_flow::store::settings::change::set_value;
use tw_flow::store::settings::lookup::Scope;

const REFUSED: &str = "Model 'saga/Qwen3.5' is not supported with this account.";
fn worker_starts(w: &World) -> Vec<String> { calls(w).into_iter().filter(|c| c.starts_with("agent start") && !regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).collect() }

#[test]
fn a_refused_model_is_said_in_plain_words_and_not_taken_for_any_other_error() {
    assert_eq!(read("omp", REFUSED), Some(Refused { model: "saga/Qwen3.5".into(), signin: String::new(), plain: "omp can't use the model saga/Qwen3.5".into() }));
    for other in ["Selected model is at capacity. Please try a different model.", "You've hit your usage limit.", "stream disconnected before completion"] { assert_eq!(read("omp", other), None, "{other}"); }
}

#[test]
fn a_model_the_board_gave_that_is_refused_starts_the_program_again_on_its_own_default_and_says_so() {
    let w = cut_world("30", json!({ "worker.agent": "omp/saga/Qwen3.5" }));
    w.script(json!({ "worker": [{ "ends": { "stopReason": "error", "errorMessage": REFUSED } }, { "status": "working" }] }));
    let id = w.add("Wrong model");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    let s = worker_starts(&w);
    assert_eq!(s.len(), 2, "{s:?}");
    assert!(s[0].contains(" --model saga/Qwen3.5"), "{}", s[0]);
    assert!(!s[1].contains(" --model "), "on its own default model: {}", s[1]);
    assert_eq!(t.s("msg"), "omp can't use the model saga/Qwen3.5: started again on omp's own default model");
    let told = prompts(&w, t.at("link").s("pane"))[0].clone();
    assert!(told.contains("starting again on the same task after omp could not go on: omp can't use the model saga/Qwen3.5"), "{told}");
}

#[test]
fn a_refused_model_with_no_retry_left_waits_for_you_with_the_reason_and_the_next_step_and_retry_takes_the_new_one() {
    let w = cut_world("30", json!({}));
    w.script(json!({ "worker": [{ "ends": { "stopReason": "error", "errorMessage": "Model 'gpt-6.1' is not supported with this account." } }] }));
    let id = w.add("Default refused");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed");
    assert_eq!(worker_starts(&w).len(), 1, "no model was given: nothing to drop");
    assert_eq!(t.s("msg"), "Agent stopped: omp can't use the model gpt-6.1");
    let f = t.at("failure");
    assert_eq!((f.s("title"), f.at("agentCanFix"), f.at("auth")), ("Model can't be used", &json!(false), &json!(false)));
    assert!(f.s("detail").starts_with("omp can't use the model gpt-6.1. The board gave omp no model"), "{}", f.s("detail"));
    assert!(f.s("next").contains(&format!("set worker.agent omp/<model> --task {id}")), "{}", f.s("next"));
    let pane = w.state().arr("panes").iter().find(|p| p.s("pane_id") == t.at("link").s("pane")).cloned().unwrap();
    assert!(pane.at("agent").is_null(), "the program is ended, so that a retry starts it again: {pane}");
    // You choose a name it can use, and retry: it starts again on that one.
    set_value("worker.agent", &json!("omp/saga/Qwen3.6"), &Scope::task(&t)).unwrap();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    tw_flow::actions::finish_line::retry(&id).unwrap();
    let t = settle(&id);
    let s = worker_starts(&w);
    assert_eq!(s.len(), 2, "{s:?}");
    assert!(s[1].contains(" --model saga/Qwen3.6"), "{}", s[1]);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
}
