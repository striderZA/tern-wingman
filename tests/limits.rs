//! Limits on time and tokens (limit.time, limit.tokens): a run that reaches its limit is stopped once, its work kept
//! and nothing merged ("stopped at its 2h limit"); continue, a higher limit, a reply or "take it as it is" carry on.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::json::*;

fn at_work(w: &World, settings: serde_json::Value) -> String {
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }, { "status": "working" }, { "status": "working" }, { "status": "working" }, { "status": "working" }], "reviewer": [{ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } }] }));
    let id = w.add("Long work");
    delegate_with(&id, settings);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working");
    tw_flow::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
    id
}
fn tick(w: &World, now: i64) { let carry = |id: &str| { let _ = tw_flow::actions::limits::carry_on(id, true); }; tw_flow::limits::tick::limits_tick(&board_rows(), now, Some(&carry)); }
fn pane(w: &World, id: &str, status: &str) { set_status(w, task(id).at("link").s("pane"), status); }

