//! Worker crash recovery (WNG-66): the gate restarts an omp worker once, in the same worktree and session (the dead
//! block closes and a fresh tab opens), without sending its prompt again, only when Tern, the pane exit record and
//! the saved conversation all agree.
//! Clean exits, dispose and signal markers, a close, a board stop and missing evidence stay manual; a second exit
//! fails the task.
use crate::common::*;
use serde_json::{json, Value};
use tw_flow::json::*;
use tw_flow::store::tasks::patch;
use tw_flow::tern::Tern;

const SET: &str = "worker.crashRecovery";
/// Stands in a verified or unverified platform on this test's thread and clears it on drop (None: the real platform).
struct Platform;
impl Platform {
    fn set(on: bool) -> Self { tw_flow::hook::crash::set_platform_verified(Some(on)); Platform }
}
impl Drop for Platform { fn drop(&mut self) { tw_flow::hook::crash::set_platform_verified(None); } }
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
fn verified_world(on: bool) -> (World, Platform) { let p = Platform::set(true); (gate_world(on), p) }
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
    let (w, _p) = verified_world(false);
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
fn a_hard_kill_with_full_evidence_resumes_the_same_session_in_the_same_worktree_without_replaying_the_prompt() {
    let (w, _p) = verified_world(true);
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
    assert_eq!(tab_calls(&w), tabs, "the same board workspace; the restart keeps the task's board pane record");
    assert_eq!(t.i("crashRetries"), 1);
    assert_eq!((t.i("checkFails"), t.i("reviewRounds"), t.i("prRounds")), (2, 1, 1), "counters are not reset");
    assert_eq!(t.at("limitStop"), &json!({ "what": "tokens", "limit": "1k", "role": "agent", "used": 10, "at": 1 }), "limits are not reset");
    assert_eq!(t.at("runCarry"), &json!({ "ms": 5, "from": 1 }));
    assert_eq!(t.s("stage"), "working");
}

#[test]
fn a_second_exit_after_one_recovery_fails_the_task() {
    let (w, _p) = verified_world(true);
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
fn an_unverified_platform_stays_manual_even_with_the_setting_on() {
    let _p = Platform::set(false);
    let w = gate_world(true);
    let (id, pane) = working(&w, "Unverified platform");
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    assert_eq!(task(&id).s("stage"), "working");
    assert!(agent_of(&w, &pane).is_null());
    assert_eq!(task(&id).i("crashRetries"), 0);
}
#[test]
fn an_older_signal_marker_before_a_new_activation_does_not_block_recovery() {
    let (w, _p) = verified_world(true);
    let (id, pane) = working(&w, "Resumed then killed");
    let file = transcript_of(&id);
    append(&file, json!({ "type": "custom", "customType": "session_exit", "reason": "sighup", "kind": "signal" }));
    append(&file, json!({ "type": "custom", "customType": "session_activation" }));
    append(&file, json!({ "type": "message", "id": "u2", "timestamp": 9_000, "message": { "role": "user", "content": [{ "type": "text", "text": "Continue." }] } }));
    append(&file, json!({ "type": "message", "id": "a2", "timestamp": 9_001, "message": { "role": "assistant", "content": [], "stopReason": "toolUse" } }));
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 2, "the earlier run's signal marker is not this run's exit");
    assert_eq!(task(&id).i("crashRetries"), 1);
}
#[test]
fn the_settle_window_holds_the_restart_before_a_close_can_follow() {
    let (w, _p) = verified_world(true);
    let (id, pane) = working(&w, "Close inside settle");
    let t0 = tw_flow::clock::now();
    tw_flow::clock::set(Some(t0));
    pane_exit(&w, &pane, 1);
    on_pane(&w, &pane);
    // One second later a close can still follow. The gate must not have decided, and running any queued crash job now
    // would be a restart the settle window exists to prevent.
    tw_flow::clock::advance(1_000);
    reconcile_now(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1, "no restart before the settle window");
    assert_eq!(task(&id).i("crashRetries"), 0);
    // The pane closes inside the window: the exit must stay manual even after the window elapses.
    pane_close(&w, &pane);
    on_pane(&w, &pane);
    tw_flow::clock::advance(5_000);
    reconcile_now(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1, "a close after the exit never restarts");
    assert_eq!(task(&id).i("crashRetries"), 0);
    let t = task(&id);
    assert_eq!(t.s("stage"), "failed", "a close is an actionable failure, not a working task holding a slot");
    assert_eq!(t.at("failure").s("title"), "The agent's terminal was closed");
    assert!(w.pane_of(&t).is_null(), "the board forgot the closed pane");
}
#[test]
fn a_close_after_an_exit_never_restarts() {
    let (w, _p) = verified_world(true);
    let (id, pane) = working(&w, "Closed after exit");
    crash_at(&w, &pane, 1);
    pane_close(&w, &pane);
    on_pane(&w, &pane);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    assert_eq!(task(&id).s("stage"), "failed");
    assert_eq!(task(&id).i("crashRetries"), 0);
    assert!(w.pane_of(&task(&id)).is_null(), "the board forgot the closed pane");
}

#[test]
fn a_pane_tern_no_longer_lists_is_closed_and_never_restarts() {
    let (w, _p) = verified_world(true);
    let (id, pane) = working(&w, "Unlisted");
    w.patch(|s| {
        if let Some(p) = s["panes"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p.s("pane_id") == pane)) { p["unlisted"] = json!(true); }
    });
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    let t = task(&id);
    assert_eq!(t.s("stage"), "failed");
    assert_eq!(t.i("crashRetries"), 0);
    assert!(w.pane_of(&t).is_null(), "the board forgot the closed pane");
}

#[test]
fn a_confirmed_close_fails_the_task_clears_its_pane_and_frees_the_slot_without_restart() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.agents": 1 }), ..Default::default() });
    w.script(json!({ "worker": [{ "ends": { "stopReason": "toolUse" }, "status": "working" }, { "ends": { "stopReason": "toolUse" }, "status": "working" }] }));
    let (id, pane) = working(&w, "Closed pane");
    let id2 = w.add("Waits for the slot");
    delegate(&id2);
    assert_eq!(settle(&id2).s("stage"), "queued");
    // The window stops listing the pane while the board's stash still points at it: a CLI close or a killed session.
    w.patch(|s| {
        if let Some(p) = s["panes"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p.s("pane_id") == pane)) { p["unlisted"] = json!(true); }
    });
    reconcile_now(&w, &id);
    let t = task(&id);
    assert_eq!(t.s("stage"), "failed");
    assert_eq!(t.s("msg"), "The agent's terminal was closed");
    assert_eq!(t.at("failure").s("stage"), "agent");
    assert!(t.at("failure").s("next").contains("delegate"), "{}", t.at("failure"));
    assert_eq!(t.i("crashRetries"), 0);
    assert_eq!(worker_starts(&w), 1, "no restart on a close");
    assert!(w.pane_of(&t).is_null(), "the board forgot the closed pane");
    tw_flow::actions::start::start_queued(&w.socket);
    settle(&id2);
    assert_eq!(worker_starts(&w), 2, "the freed slot started the queued task");
    assert_ne!(task(&id2).s("stage"), "queued");
}

#[test]
fn a_close_is_confirmed_only_when_tern_answers_and_unknown_evidence_changes_nothing() {
    let w = gate_world(false);
    let (id, pane) = working(&w, "Unknown close");
    w.patch(|s| {
        if let Some(p) = s["panes"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p.s("pane_id") == pane)) { p["unlisted"] = json!(true); }
        s["paneListedFails"] = json!(true);
    });
    reconcile_now(&w, &id);
    let t = task(&id);
    assert_eq!(t.s("stage"), "working");
    assert_eq!(worker_starts(&w), 1);
    assert!(w.pane_of(&t).is_object(), "the pane mapping is kept while Tern cannot answer");
    // Tern itself unreachable: nothing is cleared or failed either.
    w.patch(|s| { s["sessionListFails"] = json!(true); });
    reconcile_now(&w, &id);
    tw_flow::housekeeping::housekeeping(&w.socket, tw_flow::housekeeping::Force::Yes);
    assert_eq!(task(&id).s("stage"), "working");
    assert!(w.pane_of(&task(&id)).is_object());
    // Once Tern and its window answer that the pane is gone, the close is confirmed: failed, mapping cleared, no restart.
    w.patch(|s| { s["paneListedFails"] = json!(false); s["sessionListFails"] = json!(false); });
    reconcile_now(&w, &id);
    let t = task(&id);
    assert_eq!(t.s("stage"), "failed");
    assert_eq!(t.at("failure").s("title"), "The agent's terminal was closed");
    assert_eq!(t.i("crashRetries"), 0);
    assert_eq!(worker_starts(&w), 1);
    assert!(w.pane_of(&t).is_null());
}

#[test]
fn a_closed_worker_pane_outside_working_only_drops_its_mapping() {
    let w = world();
    let id = to_approval(&w, "Approved work");
    let pane = task(&id).at("link").t("pane");
    assert_eq!(task(&id).s("stage"), "approval");
    w.patch(|s| {
        if let Some(p) = s["panes"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p.s("pane_id") == pane)) { p["unlisted"] = json!(true); }
    });
    reconcile_now(&w, &id);
    let t = task(&id);
    assert_eq!(t.s("stage"), "approval", "the stage is not failed outside working");
    assert!(t.at("failure").is_null());
    assert_eq!(worker_starts(&w), 1, "no restart");
    assert!(w.pane_of(&t).is_null(), "the closed pane mapping is dropped");
}
#[test]
fn a_closed_task_is_started_again_by_a_reply_in_a_new_pane() {
    let w = gate_world(false);
    w.script(json!({ "worker": [{ "ends": { "stopReason": "toolUse" }, "status": "working" }, { "ends": { "stopReason": "toolUse" }, "status": "working" }] }));
    let (id, pane) = working(&w, "Closed then replied");
    w.patch(|s| {
        if let Some(p) = s["panes"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p.s("pane_id") == pane)) { p["unlisted"] = json!(true); }
    });
    reconcile_now(&w, &id);
    assert_eq!(task(&id).s("stage"), "failed");
    let said = tw_flow::actions::talk::reply(&id, "carry on", "you").unwrap();
    assert!(said.msg.contains("starting it again"), "{}", said.msg);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "task={t:?} calls={:?}", calls(&w));
    assert_eq!(worker_starts(&w), 2, "the reply started one new agent");
    let new_pane = t.at("link").t("pane");
    assert_ne!(new_pane, pane);
    assert!(w.pane_of(&t).is_object());
}

#[test]
fn a_clean_exit_never_restarts() {
    let (w, _p) = verified_world(true);
    let (id, pane) = working(&w, "Clean exit");
    crash_at(&w, &pane, 0);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    assert_eq!(task(&id).s("stage"), "working");
}

#[test]
fn a_dispose_exit_marker_never_restarts() {
    let (w, _p) = verified_world(true);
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
    let (w, _p) = verified_world(true);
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
    let (w, _p) = verified_world(true);
    let (id, pane) = working(&w, "Stopped");
    tw_flow::actions::talk::stop(&id).unwrap();
    assert_eq!(task(&id).s("stage"), "stopped");
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    settle(&id);
    assert_eq!(worker_starts(&w), 1);
    assert_eq!(task(&id).s("stage"), "stopped");
}

