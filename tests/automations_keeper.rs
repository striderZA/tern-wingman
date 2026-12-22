//! A schedule fires once when only the keeper's tick runs (what `serve` runs) and no board exists: the due tick makes the
//! task and puts an agent on it, further ticks at the same time make nothing more, and the firing is kept.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::automations::list::{self as l, Add};
use tw_flow::automations::triggers::parse_schedule;
use tw_flow::json::*;
use tw_flow::store::automations::firings_of;

const HOUR: i64 = 3600000;

#[test]
fn a_schedule_fires_once_when_only_the_keeper_tick_runs_and_no_board_exists() {
    let w = world();
    let t0 = tw_flow::clock::now(); tw_flow::clock::set(Some(t0));
    let a = l::add(Add { name: "Hourly check", prompt: "Check the build.", trigger: Some(parse_schedule("every 2h").unwrap()), repo: "", folder: &w.root, settings: Obj::new(), research: None }).unwrap();
    // not due yet: the keeper's tick makes nothing
    tw_flow::clock::advance(HOUR); tw_flow::keeper::tick_once(&w.socket);
    assert!(tw_flow::store::tasks::list(Default::default()).is_empty(), "not due yet");
    // due: one task, and an agent is put on it by the same tick
    tw_flow::clock::advance(HOUR + 1000);
    tw_flow::keeper::tick_once(&w.socket);
    let all = tw_flow::store::tasks::list(Default::default());
    assert_eq!(all.len(), 1, "the due tick makes the task");
    assert_eq!((all[0].s("title"), all[0].s("stage")), ("Hourly check", "starting"));
    assert_eq!((all[0].at("automation").s("id"), all[0].at("automation").s("cause")), (a.s("id"), "schedule"));
    // the same tick again, and another, at the same time: nothing fires twice
    tw_flow::keeper::tick_once(&w.socket);
    tw_flow::keeper::tick_once(&w.socket);
    assert_eq!(tw_flow::store::tasks::list(Default::default()).len(), 1, "a tick at the same time fires nothing more");
    let f = firings_of(a.s("id"));
    assert_eq!((f.len(), f[0].s("cause"), f[0].s("task")), (1, "schedule", all[0].s("id")));
}
