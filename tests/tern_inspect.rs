//! Occupied, stale and exited panes at the launch boundary (WNG-64 P2): before typing a launch line into a pane the
//! board asks the window what runs there. An older or unrelated program is reported, never typed into; a stale or
//! exited pane opens a fresh tab; a confirmed retry closes the failed pane and opens a fresh tab too.
use crate::common::*;
use plugin::{host, Host};
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tw_core::json::*;
use tw_core::tern::ops;

fn harness(info: Value) -> (Host, Arc<Mutex<Value>>) {
    let n = AtomicU64::new(40);
    let info = Arc::new(Mutex::new(info));
    let seen = info.clone();
    let h = host(move |op, p| match op {
        "layout.tab" | "layout.split" => Ok(json!({ "pane": (n.fetch_add(1, Ordering::SeqCst) + 1).to_string() })),
        "layout.close" => Ok(json!({ "pane": p.at("pane") })),
        "layout.inspect" => {
            let mut v = seen.lock().unwrap().clone();
            v["pane"] = p.at("pane").clone();
            Ok(json!({ "pane": p.at("pane"), "text": v.to_string() }))
        }
        _ => Ok(json!({})),
    });
    (h, info)
}
fn start(h: &Host, w: &World, name: &str, args: Value) -> (String, tw_core::tern::TernRes<Value>) {
    let ws = ops::answer(&h.link, "workspace.create", &json!({ "cwd": w.root.display().to_string(), "label": "T" })).unwrap();
    let pane = ws.at("root_pane").t("pane_id");
    let r = ops::answer(&h.link, "agent.start", &json!({ "name": name, "kind": "omp", "pane_id": pane, "args": args }));
    (pane, r)
}
fn tail(h: &Host, from: usize) -> Vec<(String, Value)> { h.asked.lock().unwrap()[from..].to_vec() }
fn exited_shell(h: &Host, pane: &str, real: &str) { ops::signal("agent_state", &json!({ "pane": real, "new": "exited" })); assert!(ops::answer(&h.link, "agent.get", &json!({ "target": pane })).unwrap().at("agent").is_null()); }

#[test]
fn an_occupied_pane_is_reported_and_nothing_is_typed_into_it() {
    let w = world();
    let (h, info) = harness(json!({ "listed": true, "kind": "terminal", "program": "omp", "busy": true, "at_prompt": false, "exited": false, "agents": [{ "pane": "41", "command": "omp --resume old", "state": "working", "omp_session_file": "C:/old/_old.jsonl" }] }));
    let (pane, first) = start(&h, &w, "tw-a-1", json!(["--session-id", "s-1"]));
    first.unwrap();
    let real = "41".to_string();
    exited_shell(&h, &pane, &real);
    let asked = h.asked.lock().unwrap().len();
    let e = ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-2", "kind": "omp", "pane_id": pane, "args": ["--resume", "s-1"] })).unwrap_err();
    assert_eq!(e.code, "pane_busy", "{e:?}");
    assert!(e.message.contains("still in use") && e.message.contains("did not type"), "{}", e.message);
    let after = tail(&h, asked);
    assert!(after.iter().all(|(o, _)| o == "layout.inspect"), "nothing was opened, closed or typed: {after:?}");
    // An unrelated program (no agent row) is reported too.
    *info.lock().unwrap() = json!({ "listed": true, "kind": "terminal", "program": "vim", "busy": false, "at_prompt": false, "exited": false, "agents": [] });
    let e = ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-2", "kind": "omp", "pane_id": pane, "args": ["--resume", "s-1"] })).unwrap_err();
    assert_eq!(e.code, "pane_busy", "{e:?}");
    assert!(e.message.contains("vim is running"), "{}", e.message);
    assert!(h.asked.lock().unwrap().iter().all(|(o, _)| o != "pane.write"), "no input was sent to the occupied pane");
}

#[test]
fn a_stale_pane_the_window_no_longer_lists_opens_a_fresh_tab_instead_of_being_typed_into() {
    let w = world();
    let (h, _info) = harness(json!({ "listed": false, "kind": "", "program": "", "busy": false, "at_prompt": false, "exited": false, "agents": [] }));
    let (pane, first) = start(&h, &w, "tw-a-1", json!(["--session-id", "s-1"]));
    first.unwrap();
    exited_shell(&h, &pane, "41");
    let asked = h.asked.lock().unwrap().len();
    ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-2", "kind": "omp", "pane_id": pane, "args": ["--resume", "s-1"] })).unwrap();
    let after = tail(&h, asked);
    assert_eq!(after.iter().filter(|(o, _)| o == "layout.tab").count(), 1, "a fresh tab takes the launch: {after:?}");
    assert!(!after.iter().any(|(o, _)| o == "pane.write"), "the stale pane is not typed into: {after:?}");
    assert!(!after.iter().any(|(o, _)| o == "layout.close"), "a pane Tern no longer lists is not closed: {after:?}");
}

#[test]
fn a_pane_whose_exit_the_board_missed_is_closed_and_replaced_never_typed_into() {
    let w = world();
    let (h, _info) = harness(json!({ "listed": true, "kind": "terminal", "program": "", "busy": false, "at_prompt": false, "exited": true, "agents": [] }));
    let (pane, first) = start(&h, &w, "tw-a-1", json!(["--session-id", "s-1"]));
    first.unwrap();
    exited_shell(&h, &pane, "41");
    let asked = h.asked.lock().unwrap().len();
    ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-2", "kind": "omp", "pane_id": pane, "args": ["--resume", "s-1"] })).unwrap();
    let after = tail(&h, asked);
    assert!(after.iter().any(|(o, p)| o == "layout.close" && p.t("pane") == "41"), "{after:?}");
    assert_eq!(after.iter().filter(|(o, _)| o == "layout.tab").count(), 1, "{after:?}");
    assert!(!after.iter().any(|(o, _)| o == "pane.write"), "the exited pane is not typed into: {after:?}");
}

#[test]
fn abandoning_a_failed_launch_closes_the_tab_and_clears_the_pane_binding() {
    let w = world();
    let (h, _info) = harness(json!({ "listed": true, "kind": "terminal", "program": "", "busy": false, "at_prompt": true, "exited": false, "agents": [] }));
    let (pane, first) = start(&h, &w, "tw-a-1", json!(["--session-id", "s-1"]));
    first.unwrap();
    let asked = h.asked.lock().unwrap().len();
    ops::answer(&h.link, "agent.abandon", &json!({ "pane_id": pane })).unwrap();
    let after = tail(&h, asked);
    assert!(after.iter().any(|(o, p)| o == "layout.close" && p.t("pane") == "41"), "the failed tab is closed: {after:?}");
    let e = ops::answer(&h.link, "pane.read", &json!({ "pane_id": pane, "source": "visible" })).unwrap_err();
    assert_eq!(e.code, "pane_not_ready", "an abandoned tab cannot be read: {e:?}");
    let info = ops::answer(&h.link, "pane.inspect", &json!({ "pane_id": pane })).unwrap();
    assert_eq!(info.b("listed"), false, "an abandoned pane has no real terminal to inspect: {info}");
    assert!(ops::answer(&h.link, "pane.get", &json!({ "pane_id": pane })).unwrap().at("pane").at("agent").is_null());
}

#[test]
fn a_fresh_retry_closes_the_failed_pane_and_opens_a_new_tab_without_typing() {
    let w = world();
    let (h, _info) = harness(json!({ "listed": true, "kind": "terminal", "program": "", "busy": false, "at_prompt": true, "exited": false, "agents": [] }));
    let (pane, first) = start(&h, &w, "tw-a-1", json!(["--session-id", "s-1"]));
    first.unwrap();
    let asked = h.asked.lock().unwrap().len();
    ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-1", "kind": "omp", "pane_id": pane, "args": ["--resume", "s-1"], "fresh": true })).unwrap();
    let after = tail(&h, asked);
    assert!(after.iter().any(|(o, p)| o == "layout.close" && p.t("pane") == "41"), "the failed pane is closed: {after:?}");
    assert_eq!(after.iter().filter(|(o, _)| o == "layout.tab").count(), 1, "a new tab takes the retry: {after:?}");
    assert!(!after.iter().any(|(o, _)| o == "layout.inspect" || o == "pane.write"), "a confirmed retry is never typed into the old pane: {after:?}");
}
