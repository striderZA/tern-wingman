//! What tests/automations*.rs left of the old suite: an automation turned off keeps its firings and its edits and fires
//! nothing, turned on again its schedule counts from then. The board-key test on an automation's row is not ported: each
//! of its assertions is a key or a screen of the board.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::automations::list::{self as l, Add};
use tw_flow::automations::triggers::parse_schedule;
use tw_flow::json::*;
use tw_flow::store::automations::{automation, firings_of};

const HOUR: i64 = 3600000;
fn tasks() -> Vec<Obj> { let mut v = tw_flow::store::tasks::list(Default::default()); v.sort_by_key(|t| t.s("id").split('/').nth(1).and_then(|n| n.parse::<i64>().ok()).unwrap_or(0)); v }

#[test]
fn off_an_automation_keeps_its_firings_and_edits_and_on_again_its_schedule_counts_from_then() {
    let w = world();
    let t0 = tw_flow::clock::now(); tw_flow::clock::set(Some(t0));
    let mut set = Obj::new(); set.put("reviewer.agent", "omp"); set.put("merge.by", "itself");
    let a = l::add(Add { name: "Look for old dependencies", prompt: "Check what is out of date.\nChange nothing.", trigger: Some(parse_schedule("every 2h").unwrap()), repo: "", folder: &w.root, settings: set, research: Some(true) }).unwrap();
    tw_flow::clock::advance(2 * HOUR + 1000); tw_flow::keeper::tick_once(&w.socket);
    let t = tasks().remove(0);
    assert_eq!((t.at("automation").s("id"), t.at("automation").s("name"), t.at("automation").s("cause"), t.at("automation").at("chain")), (a.s("id"), a.s("name"), "schedule", &json!([a.s("id")])));
    l::set_setting(a.s("id"), "merge.by", &json!("you")).unwrap(); l::change(a.s("id"), None, Some("New words."), None, None, None).unwrap();
    tw_flow::runner::JOBS.with(|j| j.borrow_mut().clear());
    tw_flow::store::tasks::patch(t.s("id"), |t| t.put("stage", "approval")).unwrap(); // its agent's run is not this test's
    // off: it never fires and keeps everything
    l::turn(a.s("id"), false).unwrap(); tw_flow::clock::advance(9 * HOUR); tw_flow::keeper::tick_once(&w.socket);
    assert_eq!(tasks().len(), 1); assert_eq!(firings_of(a.s("id")).len(), 1); assert_eq!(automation(a.s("id")).unwrap().s("prompt"), "New words.");
    // on again, the schedule counts from then: nothing is due at once
    l::turn(a.s("id"), true).unwrap(); assert_eq!(automation(a.s("id")).unwrap().i("nextAt"), tw_flow::clock::now() + 2 * HOUR);
    tw_flow::keeper::tick_once(&w.socket); assert_eq!(tasks().len(), 1);
    tw_flow::clock::advance(2 * HOUR); tw_flow::keeper::tick_once(&w.socket);
    let all = tasks();
    assert_eq!(all.len(), 2); assert_eq!(all[1].s("description"), "New words.");
    assert_eq!(all[1].at("settings"), &json!({ "reviewer.agent": "omp", "merge.by": "you", "research.only": true }));
}
