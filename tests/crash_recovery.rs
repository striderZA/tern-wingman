//! Worker crash recovery (WNG-66): the gate restarts an omp worker once, in the same pane, worktree and session,
//! without sending its prompt again, only when Tern, the pane exit record and the saved conversation all agree.
//! Clean exits, dispose and signal markers, a close, a board stop and missing evidence stay manual; a second exit
//! fails the task.
use crate::common::*;
use serde_json::{json, Value};
use tw_flow::json::*;
use tw_flow::store::tasks::patch;
use tw_flow::tern::Tern;

const SET: &str = "worker.crashRecovery";
fn api(w: &World) -> Tern { Tern::new(Some(w.socket.clone())) }
fn reconcile_now(w: &World, id: &str) { tw_flow::hook::reconcile(&task(id), &api(w)); }
fn worker_starts(w: &World) -> usize { starts(w).len() }
fn prompt_calls(w: &World) -> usize { calls(w).iter().filter(|c| c.starts_with("agent prompt ")).count() }
fn tab_calls(w: &World) -> usize { calls(w).iter().filter(|c| c.starts_with("tab.create") || c.starts_with("workspace.create")).count() }
fn gate_world(on: bool) -> World {
    let settings = if on { json!({ SET: true }) } else { json!({}) };
    let w = world_with(Opts { repo: true, settings, ..Default::default() });
    // The first turn stays open (Tern working) and its saved conversation ends in a tool call: an interrupted turn.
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
fn recovery_is_off_by_default_and_leaves_a_crash_manual() {
    let w = gate_world(false);
    let (id, pane) = working(&w, "Off by default");
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    assert_eq!(task(&id).s("stage"), "working");
    assert!(agent_of(&w, &pane).is_null());
    assert_eq!(task(&id).i("crashRetries"), 0);
}

#[test]
fn a_hard_kill_with_full_evidence_resumes_the_same_session_in_the_same_pane_and_worktree_without_replaying_the_prompt() {
    let w = gate_world(true);
    let (id, pane) = working(&w, "Hard kill");
    let before = task(&id);
    let (session, worktree) = (before.t("session"), before.t("worktree"));
    let tabs = tab_calls(&w);
    patch(&id, |t| {
        t.put("checkFails", 2); t.put("reviewRounds", 1); t.put("prRounds", 1);
        t.put("limitStop", json!({ "what": "tokens", "limit": "1k", "role": "agent", "used": 10, "at": 1 }));
        t.put("runCarry", json!({ "ms": 5, "from": 1 }));
    }).unwrap();
    assert_eq!(prompt_calls(&w), 1);
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    assert!(tw_flow::runner::JOBS.with(|j| j.borrow().iter().any(|(job, _, _)| job == "crash")), "the crash runner was asked once");
    let t = settle(&id);
    assert_eq!(worker_starts(&w), 2, "one restart");
    let a = agent_of(&w, &pane);
    assert!(a.is_object(), "an agent is in the same pane");
    let args: Vec<String> = a.arr("args").iter().map(text).collect();
    assert!(args.windows(2).any(|w| w == ["--resume", session.as_str()]), "{args:?}");
    assert!(!args.iter().any(|x| x == "--session-id"), "{args:?}");
    assert_eq!(prompt_calls(&w), 1, "the prompt was not sent again");
    assert!(prompts(&w, &pane).is_empty(), "the new program has no prompt yet");
    assert_eq!(t.t("worktree"), worktree);
    assert_eq!(t.at("link").t("pane"), pane);
    assert_eq!(tab_calls(&w), tabs, "no second tab or workspace");
    assert_eq!(t.i("crashRetries"), 1);
    assert_eq!((t.i("checkFails"), t.i("reviewRounds"), t.i("prRounds")), (2, 1, 1), "counters are not reset");
    assert_eq!(t.at("limitStop"), &json!({ "what": "tokens", "limit": "1k", "role": "agent", "used": 10, "at": 1 }), "limits are not reset");
    assert_eq!(t.at("runCarry"), &json!({ "ms": 5, "from": 1 }));
    assert_eq!(t.s("stage"), "working");
}

#[test]
fn a_second_exit_after_one_recovery_fails_the_task() {
    let w = gate_world(true);
    let (id, pane) = working(&w, "Repeat failure");
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 2);
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    let t = settle(&id);
    assert_eq!(worker_starts(&w), 2, "no second recovery");
    assert_eq!(t.s("stage"), "failed");
    assert_eq!(t.s("msg"), "The agent crashed again");
    assert_eq!(t.at("failure").s("stage"), "agent");
    assert!(t.at("failure").s("detail").contains("exited with status 1") && t.at("failure").s("detail").contains("restarted it once"), "{}", t.at("failure"));
    assert!(agent_of(&w, &pane).is_null());
    assert_eq!(t.i("crashRetries"), 1);
}

#[test]
fn a_close_after_an_exit_never_restarts() {
    let w = gate_world(true);
    let (id, pane) = working(&w, "Closed after exit");
    crash_at(&w, &pane, 1);
    pane_close(&w, &pane);
    on_pane(&w, &pane);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    assert_eq!(task(&id).s("stage"), "working");
    assert!(task(&id).at("last").b("gone"), "the pane was closed");
}

#[test]
fn a_pane_tern_no_longer_lists_never_restarts() {
    let w = gate_world(true);
    let (id, pane) = working(&w, "Unlisted");
    w.patch(|s| {
        if let Some(p) = s["panes"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p.s("pane_id") == pane)) { p["unlisted"] = json!(true); }
    });
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    assert_eq!(task(&id).s("stage"), "working");
}

#[test]
fn a_clean_exit_never_restarts() {
    let w = gate_world(true);
    let (id, pane) = working(&w, "Clean exit");
    crash_at(&w, &pane, 0);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    assert_eq!(task(&id).s("stage"), "working");
}

#[test]
fn a_dispose_exit_marker_never_restarts() {
    let w = gate_world(true);
    let (id, pane) = working(&w, "Disposed");
    append(&transcript_of(&id), json!({ "type": "custom", "customType": "session_exit", "reason": "dispose", "kind": "normal" }));
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    assert_eq!(task(&id).s("stage"), "working");
}

#[test]
fn a_signal_exit_marker_never_restarts() {
    let w = gate_world(true);
    let (id, pane) = working(&w, "Hangup");
    append(&transcript_of(&id), json!({ "type": "custom", "customType": "session_exit", "reason": "sighup", "kind": "signal" }));
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    assert_eq!(task(&id).s("stage"), "working");
}

#[test]
fn a_board_stop_never_restarts() {
    let w = gate_world(true);
    let (id, pane) = working(&w, "Stopped");
    tw_flow::actions::talk::stop(&id).unwrap();
    assert_eq!(task(&id).s("stage"), "stopped");
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    assert_eq!(task(&id).s("stage"), "stopped");
}

fn reviewer_starts(w: &World) -> usize { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).count() }

#[test]
fn a_reviewer_that_exits_after_its_verdict_is_not_rerun_and_one_that_exits_before_is_rerun_once() {
    let work = json!({ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." });
    let reviewer_world = |reviewer: Value| {
        let w = world_with(Opts { repo: true, settings: json!({ SET: true }), ..Default::default() });
        w.script(json!({ "worker": [work.clone()], "reviewer": reviewer }));
        w
    };
    // It wrote its verdict, then its program exited: the verdict is read, the review is not run again.
    {
        let w = reviewer_world(json!([{ "verdict": { "meets": true, "findings": [], "text": "Looks right." }, "exit": true }]));
        let id = w.add("Verdict then exit");
        delegate(&id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
        assert_eq!(reviewer_starts(&w), 1);
    }
    // Killed before a verdict, twice: one more review by itself, then the existing failure.
    {
        let dies = json!({ "status": "working", "then": { "exit": true }, "after": 2 });
        let w = reviewer_world(json!([dies.clone(), dies]));
        let id = w.add("Exit before verdict");
        delegate(&id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
        assert_eq!(reviewer_starts(&w), 2, "one more review, then failed");
        assert!(t.at("failure").s("detail").contains("the reviewer exited without a verdict"), "{}", t.at("failure"));
    }
}

#[test]
fn missing_evidence_stays_manual() {
    // No readable transcript.
    {
        let w = gate_world(true);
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
        let w = gate_world(true);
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
        let w = gate_world(true);
        let (id, pane) = working(&w, "Tern down");
        w.patch(|s| s["sessionListFails"] = json!(true));
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        settle(&id);
        assert_eq!(worker_starts(&w), 1, "Tern down: no restart");
    }
    // The conversation ends in a finished turn, not an interrupted one.
    {
        let w = gate_world(true);
        let (id, pane) = working(&w, "Finished turn");
        append(&transcript_of(&id), json!({ "type": "message", "id": "a9000", "timestamp": 9000, "message": { "role": "assistant", "content": [{ "type": "text", "text": "done" }], "stopReason": "stop" } }));
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        settle(&id);
        assert_eq!(worker_starts(&w), 1, "finished turn: no restart");
    }
    // The exit status was never recorded.
    {
        let w = gate_world(true);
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
        let w = gate_world(true);
        let (id, pane) = working(&w, "Runner alive");
        patch(&id, |t| { let mut m = tw_flow::store::files::marker(); m.put("job", "finish"); t.put("runner", json!(m)); }).unwrap();
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        assert_eq!(worker_starts(&w), 1, "live runner: no restart");
    }
}
