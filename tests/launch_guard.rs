//! Bounded omp recovery launches (WNG-64 P2, WNG-15/20): a launch that never produces an agent, or quits as it
//! starts, is waited for in a bounded interval, retried at most once in a fresh tab after confirming no live
//! replacement, and otherwise fails with a reason. An occupied pane is reported, never typed into; a delayed launch
//! that does come up is not started a second time.
use crate::common::*;
use serde_json::{json, Value};
use tw_flow::json::*;
use tw_flow::tern::Tern;

const SET: &str = "worker.crashRecovery";
struct Platform;
impl Platform {
    fn set(on: bool) -> Self { tw_flow::hook::crash::set_platform_verified(Some(on)); Platform }
}
impl Drop for Platform { fn drop(&mut self) { tw_flow::hook::crash::set_platform_verified(None); } }
fn api(w: &World) -> Tern { Tern::new(Some(w.socket.clone())) }
fn reconcile_now(w: &World, id: &str) { tw_flow::hook::reconcile(&task(id), &api(w)); }
fn worker_starts(w: &World) -> usize { starts(w).len() }
fn reviewer_starts(w: &World) -> usize { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).count() }
fn prompt_calls(w: &World) -> usize { calls(w).iter().filter(|c| c.starts_with("agent prompt ")).count() }
fn ms(name: &str, v: i64) { unsafe { std::env::set_var(name, v.to_string()) } }
fn launch_waits(ms_total: i64, step: i64) { ms("TERN_WINGMAN_LAUNCH_MS", ms_total); ms("TERN_WINGMAN_LAUNCH_STEP_MS", step); }
fn gate_world() -> World {
    let w = world_with(Opts { repo: true, settings: json!({ SET: true }), ..Default::default() });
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
fn recovery_starts(w: &World) -> Vec<String> { calls(w).into_iter().filter(|c| c.starts_with("agent start") && c.contains("--resume")).collect() }
fn transcript_of(id: &str) -> std::path::PathBuf {
    let t = task(id);
    tw_flow::agents::adapter::transcript("omp", &t.t("session"), &tw_flow::store::repos::cwd_of(&t)).expect("the session file exists")
}

#[test]
fn a_recovery_launch_that_never_produces_an_agent_retries_once_in_a_fresh_tab_then_fails_with_a_reason() {
    let _p = Platform::set(true);
    let w = gate_world();
    launch_waits(30, 10);
    let (id, pane) = working(&w, "Never ready");
    let session = task(&id).t("session");
    w.patch(|s| {
        s["neverReady"] = json!(5);
        for p in s["panes"].as_array_mut().unwrap() {
            if p.s("pane_id") == pane { p["screen"] = json!("omp: fatal: model not found"); }
        }
    });
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    let t = settle(&id);
    assert_eq!(worker_starts(&w), 3, "the first start, the recovery, and its one retry");
    let recovery = recovery_starts(&w);
    assert_eq!(recovery.len(), 2, "{recovery:?}");
    assert!(recovery.iter().all(|c| c.contains(&session)), "both try the same session: {recovery:?}");
    assert!(recovery[1].ends_with(" fresh"), "the retry opens a fresh tab, never typing into the failed pane: {recovery:?}");
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    let detail = t.at("failure").t("detail");
    assert!(detail.contains("did not come up within") && detail.contains("2 attempts"), "{detail}");
    assert!(detail.contains("The last lines of its terminal") && detail.contains("fatal: model not found"), "the screen was read before the failed tab was abandoned: {detail}");
    assert_eq!(t.i("crashRetries"), 1, "within the one recovery budget");
    assert_eq!(prompt_calls(&w), 1, "no prompt was replayed");
    assert!(agent_of(&w, &pane).is_null(), "the failed launch was abandoned, not left as an agent");
    assert!(!tw_flow::runner::JOBS.with(|j| j.borrow().iter().any(|(job, _, _)| job == "crash")), "no second crash runner");
}

#[test]
fn a_recovery_launch_that_quits_as_it_started_retries_once_and_fails_if_it_quits_again() {
    let _p = Platform::set(true);
    // It quits once, then the retry comes up in the same session.
    {
        let w = gate_world();
        launch_waits(30, 10);
        let (id, pane) = working(&w, "Quit once");
        let session = task(&id).t("session");
        w.patch(|s| s["quitOnStart"] = json!(1));
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
        assert_eq!(worker_starts(&w), 3, "one retry after the quick exit");
        let recovery = recovery_starts(&w);
        assert_eq!(recovery.len(), 2, "{recovery:?}");
        assert!(recovery.iter().all(|c| c.contains(&session)));
        assert!(recovery[1].ends_with(" fresh"), "{recovery:?}");
        assert_eq!((t.i("crashRetries"), prompt_calls(&w)), (1, 1));
    }
    // It quits on both attempts: failed with the reason.
    {
        let w = gate_world();
        launch_waits(30, 10);
        let (id, pane) = working(&w, "Quit twice");
        w.patch(|s| s["quitOnStart"] = json!(5));
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        let t = settle(&id);
        assert_eq!(worker_starts(&w), 3, "one retry at most");
        assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
        let detail = t.at("failure").t("detail");
        assert!(detail.contains("quit as it started") && detail.contains("2 attempts"), "{detail}");
    }
}

#[test]
fn a_delayed_same_session_launch_is_waited_for_and_a_late_start_never_gets_a_second_agent() {
    let _p = Platform::set(true);
    // A launch that takes a couple of looks is simply waited for; there is no retry.
    {
        let w = gate_world();
        launch_waits(1000, 100);
        let (id, pane) = working(&w, "Delayed");
        let session = task(&id).t("session");
        w.patch(|s| s["readyAfter"] = json!(1));
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
        assert_eq!(worker_starts(&w), 2, "one recovery launch, no retry: {:?}", recovery_starts(&w));
        assert!(recovery_starts(&w)[0].contains(&session));
    }
    // It comes up only after the timeout; the guard sees the live replacement and does not launch a second one.
    {
        let w = gate_world();
        launch_waits(10, 100);
        let (id, pane) = working(&w, "Late");
        w.patch(|s| s["readyAfter"] = json!(2));
        crash_at(&w, &pane, 1);
        after_settle(&w, &id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
        assert_eq!(worker_starts(&w), 2, "the live replacement was taken, not restarted: {:?}", recovery_starts(&w));
        assert!(!recovery_starts(&w)[0].ends_with(" fresh"));
    }
}

#[test]
fn a_resumed_launch_whose_row_never_reports_the_session_retries_once_then_fails() {
    let _p = Platform::set(true);
    let w = gate_world();
    launch_waits(30, 10);
    let (id, pane) = working(&w, "Hung resume");
    // Tern sees an idle omp row launched with --resume <session>, but omp never reports the session file: it did not
    // come up as the intended session.
    w.patch(|s| s["noSessionFile"] = json!(true));
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    let t = settle(&id);
    assert_eq!(worker_starts(&w), 3, "the recovery and its one retry, no more");
    let recovery = recovery_starts(&w);
    assert_eq!(recovery.len(), 2, "{recovery:?}");
    assert!(recovery[1].ends_with(" fresh"), "{recovery:?}");
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    let detail = t.at("failure").t("detail");
    assert!(detail.contains("did not come up within") && detail.contains("2 attempts"), "{detail}");
    assert_eq!(prompt_calls(&w), 1);
}

#[test]
fn an_unconfirmed_replacement_check_leaves_the_tab_open_and_reports_it() {
    let _p = Platform::set(true);
    let w = gate_world();
    launch_waits(10, 100);
    let (id, pane) = working(&w, "Unconfirmed");
    // Two looks succeed (the wait), then the window stops answering the replacement check.
    w.patch(|s| { s["neverReady"] = json!(5); s["probeFailsAfter"] = json!(2); });
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    let t = settle(&id);
    assert_eq!(worker_starts(&w), 2, "no retry while the replacement could not be checked");
    assert!(!calls(&w).iter().any(|c| c == "agent.abandon"), "the unconfirmed tab was closed: {:?}", calls(&w));
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    assert!(t.at("failure").t("detail").contains("could not confirm"), "{}", t.at("failure"));
    assert_eq!(prompt_calls(&w), 1);
}

#[test]
fn a_preexisting_activation_does_not_count_as_this_launchs_readiness() {
    let _p = Platform::set(true);
    let w = gate_world();
    launch_waits(30, 10);
    let (id, pane) = working(&w, "Old activation");
    // An earlier restore/launch already wrote an activation after the last message; this launch produces no live
    // intended session, so the old line must not make it look ready.
    let file = transcript_of(&id);
    let mut out = std::fs::OpenOptions::new().append(true).open(&file).unwrap();
    std::io::Write::write_all(&mut out, format!("{}\n", json!({ "type": "custom", "customType": "session_activation" })).as_bytes()).unwrap();
    drop(out);
    w.patch(|s| s["noSessionFile"] = json!(true));
    crash_at(&w, &pane, 1);
    after_settle(&w, &id);
    let t = settle(&id);
    assert_eq!(worker_starts(&w), 3, "one recovery launch and its one retry");
    let recovery = recovery_starts(&w);
    assert_eq!(recovery.len(), 2, "{recovery:?}");
    assert!(recovery[1].ends_with(" fresh"), "{recovery:?}");
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    let detail = t.at("failure").t("detail");
    assert!(detail.contains("did not come up within") && detail.contains("2 attempts"), "{detail}");
}

#[test]
fn a_start_whose_omp_has_no_model_selected_fails_at_readiness_without_typing_or_pressing_enter() {
    let w = gate_world(); launch_waits(200, 10);
    w.patch(|s| {
        s["noModel"] = json!(true);
        s["startScreen"] = json!("omp\nv19.8.14\nNo model selected.\nUse /login, set an API key environment variable, or create C:/tmp/agent.db\nThen use /model to select a model.");
        s["panes"].as_array_mut().unwrap().push(json!({ "pane_id": "w0:p0", "workspace_id": "w0", "tab_id": "w0:t0", "cwd": "/", "agent": Value::Null, "typed": [], "keys": [] }));
    });
    let id = w.add("No model"); delegate(&id); let t = settle(&id);
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure")); assert_eq!(t.at("failure").t("stage"), "start", "{}", t.at("failure"));
    let calls = calls(&w);
    let starts: Vec<&String> = calls.iter().filter(|c| c.starts_with("agent start")).collect();
    assert_eq!(starts.len(), 2, "one launch and its one fresh-tab retry: {starts:?}");
    assert!(starts[1].ends_with(" fresh"), "the retry never types into the failed pane: {starts:?}");
    assert!(!calls.iter().any(|c| c.starts_with("agent prompt") || c.starts_with("agent send-keys")), "nothing was typed or pressed into the failed pane: {calls:?}");
    assert!(t.at("sent").is_null() && t.at("unsent").is_null(), "no prompt sat unsent: {t:?}");
    let f = t.at("failure"); let detail = f.t("detail");
    assert!(detail.contains("no model selected") && detail.contains("2 attempts"), "{detail}");
    assert!(detail.contains("The last lines of its terminal") && detail.contains("No model selected"), "the screen was read before the failed tab was abandoned: {detail}");
    assert!(f.t("next").contains("worker.agent") && f.t("next").contains("delegate again"), "{f}");
    assert_eq!(worker_starts(&w), 2, "no extra launch"); assert!(agent_of(&w, &task(&id).at("link").s("pane")).is_null(), "the failed launch was abandoned");
    let unrelated = w.state().arr("panes").iter().find(|p| p.s("pane_id") == "w0:p0").cloned().unwrap();
    assert!(unrelated.arr("typed").is_empty() && unrelated.arr("keys").is_empty(), "an unrelated pane received input: {unrelated}");
}

#[test]
fn a_slow_but_valid_startup_is_waited_for_and_not_rejected() {
    {
        let w = gate_world(); launch_waits(1000, 10); w.patch(|s| s["startupLooks"] = json!(3));
        let id = w.add("Slow fresh"); delegate(&id); let t = settle(&id);
        assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
        assert_eq!(worker_starts(&w), 1, "the slow start is waited for, not retried: {:?}", calls(&w)); assert_eq!(prompt_calls(&w), 1, "the prompt is handed over once");
    }
    {
        let w = gate_world(); launch_waits(1000, 10);
        let (id, pane) = working(&w, "Slow resume");
        w.patch(|s| s["startupLooks"] = json!(2));
        crash_at(&w, &pane, 1); after_settle(&w, &id);
        let t = settle(&id); assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
        assert_eq!(worker_starts(&w), 2, "one recovery launch, no retry: {:?}", recovery_starts(&w)); assert_eq!(prompt_calls(&w), 1);
    }
    // A Tern that never reports a model is tolerated: after the timeout the live matching row is taken, not retried.
    {
        let w = gate_world(); launch_waits(30, 10); w.patch(|s| s["startupLooks"] = json!(99));
        let id = w.add("No model metadata"); delegate(&id); let t = settle(&id);
        assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
        assert_eq!(worker_starts(&w), 1, "no retry when a row never reports a model: {:?}", calls(&w)); assert_eq!(prompt_calls(&w), 1);
    }
}

#[test]
fn an_occupied_pane_is_reported_and_the_restart_is_never_launched_into_it() {
    let w = gate_world();
    let (id, pane) = working(&w, "Occupied");
    // The recorded agent is gone from Tern's view but its pane still hosts a program (an older omp): not exited.
    w.patch(|s| {
        for p in s["panes"].as_array_mut().unwrap() {
            if p.s("pane_id") == pane { p["agent"] = Value::Null; p["exited"] = Value::Null; p["occupied"] = json!("omp"); }
        }
    });
    tw_flow::runner::spawn_runner("restart", &id, &[]);
    let t = settle(&id);
    assert_eq!(worker_starts(&w), 1, "no launch was attempted into the occupied pane: {:?}", calls(&w));
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    let f = t.at("failure");
    assert!(f.t("detail").contains("still in use") && f.t("detail").contains("did not type"), "{f}");
    assert!(f.t("next").contains("End what runs") || f.t("detail").contains("End what runs"), "{f}");
}

#[test]
fn a_reviewer_launch_that_never_produces_an_agent_retries_once_then_fails_with_a_reason() {
    let w = world_with(Opts { repo: true, settings: json!({}), ..Default::default() });
    launch_waits(30, 10);
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }] }));
    w.patch(|s| s["neverReadyReviewer"] = json!(5));
    let id = w.add("Reviewer never ready");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(reviewer_starts(&w), 2, "one reviewer launch and its one retry");
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    let detail = t.at("failure").t("detail");
    assert!(detail.contains("did not come up within") && detail.contains("2 attempts"), "{}", t.at("failure"));
}
