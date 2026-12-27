//! The settle window of worker crash recovery: a pane exit must wait 5 s before the gate may classify it, so a close
//! that follows the exit about a second later (WNG-64/65) can still turn the case manual.
use crate::common::*;
use serde_json::json;
use tw_flow::json::*;
use tw_flow::tern::Tern;

struct Platform;
impl Platform {
    fn set(on: bool) -> Self { tw_flow::hook::crash::set_platform_verified(Some(on)); Platform }
}
impl Drop for Platform { fn drop(&mut self) { tw_flow::hook::crash::set_platform_verified(None); } }
fn api(w: &World) -> Tern { Tern::new(Some(w.socket.clone())) }
fn reconcile_now(w: &World, id: &str) { tw_flow::hook::reconcile(&task(id), &api(w)); }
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

#[test]
fn the_settle_window_holds_the_restart_before_a_close_can_follow() {
    let _p = Platform::set(true);
    let w = gate_world();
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
    assert_eq!(starts(&w).len(), 1, "no restart before the settle window");
    assert_eq!(task(&id).i("crashRetries"), 0);
    // The pane closes inside the window: the exit must stay manual even after the window elapses.
    pane_close(&w, &pane);
    on_pane(&w, &pane);
    tw_flow::clock::advance(5_000);
    reconcile_now(&w, &id);
    settle(&id);
    assert_eq!(starts(&w).len(), 1, "a close after the exit never restarts");
    assert_eq!(task(&id).i("crashRetries"), 0);
    assert_eq!(task(&id).s("stage"), "working");
    assert!(task(&id).at("last").b("gone"), "the pane was closed");
}
