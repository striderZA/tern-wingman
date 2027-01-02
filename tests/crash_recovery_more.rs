//! Worker crash recovery when the evidence is missing or disagrees: no readable transcript, Tern silent or down, a
//! finished turn, an exit without a status, or a runner still alive. Every one stays manual.
use crate::common::*;
use serde_json::json;
use tw_flow::json::*;
use tw_flow::store::tasks::patch;

fn gate_world() -> World { crash_world(true) }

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
