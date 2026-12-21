//! limit.tokens and what the board does by itself: a review's tokens are the task's too, and at the limit findings
//! do not go back and ready work does not merge, until the limit is higher; reviewed work with nothing to land stops too.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use tw_flow::json::*;
use tw_flow::limits::run::used_of;
use tw_flow::store::settings::{change::set_value, lookup::Scope};

fn line(file: &Path, o: Value) { use std::io::Write; if let Some(d) = file.parent() { std::fs::create_dir_all(d).unwrap(); } std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap().write_all(format!("{o}\n").as_bytes()).unwrap(); }
fn prompt(file: &Path, at: i64) { line(file, json!({ "type": "user", "uuid": format!("u{at}"), "timestamp": tw_flow::clock::iso(at), "message": { "role": "user", "content": "Go on." } })); }
fn reply(file: &Path, at: i64, tokens: i64) { line(file, json!({ "type": "assistant", "uuid": format!("a{at}"), "timestamp": tw_flow::clock::iso(at), "message": { "id": format!("msg_{at}"), "role": "assistant", "stop_reason": "end_turn", "usage": { "input_tokens": 10, "cache_creation_input_tokens": 20, "cache_read_input_tokens": tokens - 40, "output_tokens": 10 }, "content": [{ "type": "text", "text": "Done." }] } })); }
fn pane(w: &World, id: &str, status: &str) {
    let p = task(id).at("link").t("pane");
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!(status); x["agent"]["seq"] = json!(seq); x["agent"]["completion"] = json!(seq); } } });
    on_pane(w, &p);
}
fn reported(id: &str, file: &Path) { tw_flow::turn::turn_ended(id, "agent", "tok", 0, &[json!({ "session_id": "s1", "transcript_path": file.display().to_string() }).to_string()]); }
fn tick(w: &World, now: i64) { let c = |id: &str| { let _ = tw_flow::actions::limits::carry_on(id, true); }; tw_flow::limits::tick::limits_tick(&board_rows(), now, Some(&c)); }
/// A reviewer's turn: the review ends having used the tokens of its recorded ending, with these findings.
fn review(fixture: &str, findings: Value) -> Value { json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": findings }, "ends": fixture }) }
fn at_work(w: &World, settings: Value, reviewer: Vec<Value>) -> String {
    w.script(json!({ "worker": vec![json!({ "status": "working" }); 6], "reviewer": reviewer }));
    let id = w.add("Long work");
    delegate_with(&id, settings);
    assert_eq!(settle(&id).s("stage"), "working");
    tw_flow::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
    id
}
fn n_prompts(w: &World, id: &str) -> usize { prompts(w, task(id).at("link").s("pane")).len() }


