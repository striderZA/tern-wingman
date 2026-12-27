//! Worker crash recovery when the evidence is missing or disagrees: no readable transcript, Tern silent or down, a
//! finished turn, an exit without a status, or a runner still alive. Every one stays manual.
use crate::common::*;
use serde_json::{json, Value};
use tw_flow::json::*;
use tw_flow::store::tasks::patch;
use tw_flow::tern::Tern;

struct Platform;
impl Platform {
    fn set(on: bool) -> Self { tw_flow::hook::crash::set_platform_verified(Some(on)); Platform }
}
impl Drop for Platform { fn drop(&mut self) { tw_flow::hook::crash::set_platform_verified(None); } }
fn api(w: &World) -> Tern { Tern::new(Some(w.socket.clone())) }
fn reconcile_now(w: &World, id: &str) { tw_flow::hook::reconcile(&task(id), &api(w)); }
fn worker_starts(w: &World) -> usize { starts(w).len() }
fn gate_world() -> World {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.crashRecovery": true }), ..Default::default() });
    w.script(json!({ "worker": [{ "ends": { "stopReason": "toolUse" }, "status": "working" }] }));
    w
}
fn working(w: &World, title: &str) -> (String, String) {
    let id = w.add(title);
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    (id, t.at("link").t("pane"))
}
fn crash_at(w: &World, pane: &str, status: i64) {
    tw_flow::clock::set(Some(tw_flow::clock::now()));
    pane_exit(w, pane, status);
    on_pane(w, pane);
}
fn after_settle(w: &World, id: &str) {
    tw_flow::clock::advance(6_000);
    reconcile_now(w, id);
}
fn transcript_of(id: &str) -> std::path::PathBuf {
    let t = task(id);
    tw_flow::agents::adapter::transcript("omp", &t.t("session"), &tw_flow::store::repos::cwd_of(&t)).expect("the session file exists")
}
fn append(file: &std::path::Path, v: Value) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().append(true).open(file).unwrap();
    writeln!(f, "{v}").unwrap();
}

#[test]
fn missing_evidence_stays_manual() {
    let _p = Platform::set(true);
    // No readable transcript.
    {
        let w = gate_world();
        let (id, pane) = working(&w, "No transcript");
        std::fs::remove_file(transcript_of(&id)).unwrap();
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        settle(&id);
        assert_eq!(worker_starts(&w), 1, "no transcript: no restart");
        assert_eq!(task(&id).s("stage"), "working");
    }
    // Tern does not answer for the pane list.
    {
        let w = gate_world();
        let (id, pane) = working(&w, "Tern silent");
        w.patch(|s| s["paneListedFails"] = json!(true));
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        settle(&id);
        assert_eq!(worker_starts(&w), 1, "Tern silent: no restart");
        assert_eq!(task(&id).s("stage"), "working");
    }
    // Tern is not connected at all.
    {
        let w = gate_world();
        let (id, pane) = working(&w, "Tern down");
        w.patch(|s| s["sessionListFails"] = json!(true));
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        settle(&id);
        assert_eq!(worker_starts(&w), 1, "Tern down: no restart");
    }
    // The conversation ends in a finished turn, not an interrupted one.
    {
        let w = gate_world();
        let (id, pane) = working(&w, "Finished turn");
        append(&transcript_of(&id), json!({ "type": "message", "id": "a9000", "timestamp": 9000, "message": { "role": "assistant", "content": [{ "type": "text", "text": "done" }], "stopReason": "stop" } }));
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        settle(&id);
        assert_eq!(worker_starts(&w), 1, "finished turn: no restart");
    }
    // The exit status was never recorded.
    {
        let w = gate_world();
        let (id, pane) = working(&w, "No status");
        crash_at(&w, &pane, 1);
        w.patch(|s| {
            if let Some(p) = s["panes"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p.s("pane_id") == pane)) { p["exited"] = json!({ "at": tw_flow::clock::now() }); }
        });
        after_settle(&w, &id);
        settle(&id);
        assert_eq!(worker_starts(&w), 1, "no status: no restart");
    }
    // The runner that owns the task is still live.
    {
        let w = gate_world();
        let (id, pane) = working(&w, "Runner alive");
        patch(&id, |t| { let mut m = tw_flow::store::files::marker(); m.put("job", "finish"); t.put("runner", json!(m)); }).unwrap();
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        assert_eq!(worker_starts(&w), 1, "live runner: no restart");
    }
}
