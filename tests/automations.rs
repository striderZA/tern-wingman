//! Automations: turned on and off, fired now and removed, and a schedule that makes a task and starts it by the keeper's
//! tick, with the board closed. What the board's keys did is the store calls they make: the board's own screen is not
//! ported (it has no board here).
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::automations::list::{self as l, Add};
use tw_flow::automations::triggers::{parse_event, parse_schedule};
use tw_flow::json::*;
use tw_flow::store::automations::automation;

const HOUR: i64 = 3600000;
fn three(w: &World) -> Vec<Obj> {
    let mut s = Obj::new(); s.put("reviewer.agent", "omp"); s.put("merge.by", "itself");
    vec![
        l::add(Add { name: "Look for old dependencies", prompt: "Check which dependencies are out of date.\nOpen one pull request per major bump.", trigger: Some(parse_schedule("every 2h").unwrap()), repo: "", folder: &w.root, settings: s, research: None }).unwrap(),
        l::add(Add { name: "Release note after a merge", prompt: "Write the release note.", trigger: Some(parse_event("merged", true).unwrap()), repo: "", folder: &w.root, settings: Obj::new(), research: None }).unwrap(),
        l::add(Add { name: "Nightly audit", prompt: "Audit.", trigger: Some(parse_schedule("daily 03:00").unwrap()), repo: "", folder: &w.root, settings: Obj::new(), research: Some(true) }).unwrap(),
    ]
}

#[test]
fn the_automations_turn_fire_and_remove_without_the_board() {
    let w = world();
    tw_flow::clock::set(Some(tw_flow::clock::now()));
    w.add("Mine");
    let all = three(&w);
    l::turn(all[2].s("id"), false).unwrap();
    // off: it never fires; space turns it on again
    l::turn(all[0].s("id"), false).unwrap();
    assert_eq!(automation(all[0].s("id")).unwrap().at("on"), &json!(false));
    l::turn(all[0].s("id"), true).unwrap();
    // fire now: a task is added and an agent put on it
    let f = tw_flow::automations::fire::fire(all[0].s("id"), tw_flow::automations::told::Cause::Run, tw_flow::clock::now()).unwrap();
    assert_eq!(f.s("task"), "proj/2");
    assert_eq!(task("proj/2").s("stage"), "starting");
    // firing again while its last task is still worked on is a written skip, not a second task
    let again = tw_flow::automations::fire::fire(all[0].s("id"), tw_flow::automations::told::Cause::Run, tw_flow::clock::now()).unwrap();
    assert_eq!(again.s("skipped"), "its last task, proj/2, is still being worked on");
    // remove: the automation goes and the tasks it made stay
    l::remove(all[1].s("id")).unwrap();
    assert_eq!(tw_flow::store::automations::automations().iter().map(|a| a.t("name")).collect::<Vec<_>>(), vec!["Look for old dependencies", "Nightly audit"]);
    assert_eq!(tw_flow::store::tasks::list(Default::default()).len(), 2);
}

#[test]
fn a_schedule_makes_a_task_and_starts_it_with_the_board_closed_and_off_never_fires() {
    let w = world();
    let t0 = tw_flow::clock::now(); tw_flow::clock::set(Some(t0));
    let mut set = Obj::new(); set.put("reviewer.agent", "omp"); set.put("merge.by", "itself");
    let a = l::add(Add { name: "Look for old dependencies", prompt: "Check what is out of date.\nChange nothing.", trigger: Some(parse_schedule("every 2h").unwrap()), repo: "", folder: &w.root, settings: set, research: Some(true) }).unwrap();
    assert_eq!(a.at("settings"), &json!({ "reviewer.agent": "omp", "merge.by": "itself", "research.only": true }));
    assert_eq!((a.s("repo"), a.i("nextAt")), ("proj", t0 + 2 * HOUR));
    tw_flow::keeper::tick_once(&w.socket); tw_flow::clock::advance(HOUR); tw_flow::keeper::tick_once(&w.socket);
    assert!(tw_flow::store::tasks::list(Default::default()).is_empty(), "not due yet");
    tw_flow::clock::advance(HOUR + 1000); tw_flow::keeper::tick_once(&w.socket);
    let all = tw_flow::store::tasks::list(Default::default());
    assert_eq!(all.len(), 1);
    let t = &all[0];
    assert_eq!((t.s("title"), t.s("description")), ("Look for old dependencies", "Check what is out of date.\nChange nothing."));
    assert!(tw_flow::research::is_research(t));
    assert_eq!(t.s("stage"), "starting");
    assert_eq!((t.at("automation").s("id"), t.at("automation").s("cause")), (a.s("id"), "schedule"));
    let rules = tw_flow::delegate::rules::rules(t);
    assert!(rules.contains("- This task was made by the automation \"Look for old dependencies\", not typed just now."), "{rules}");
    let f = tw_flow::store::automations::firings_of(a.s("id"));
    assert_eq!((f[0].s("cause"), f[0].s("what"), f[0].s("task")), ("schedule", "every 2h", t.s("id")));
    // off: it never fires and keeps everything
    tw_flow::runner::JOBS.with(|j| j.borrow_mut().clear());
    tw_flow::store::tasks::update(t.s("id"), |t| { t.put("stage", "approval"); Ok(tw_flow::store::tasks::Change::Write) }).unwrap();
    l::turn(a.s("id"), false).unwrap(); tw_flow::clock::advance(9 * HOUR); tw_flow::keeper::tick_once(&w.socket);
    assert_eq!(tw_flow::store::tasks::list(Default::default()).len(), 1);
    l::turn(a.s("id"), true).unwrap();
    assert_eq!(tw_flow::store::automations::automation(a.s("id")).unwrap().i("nextAt"), tw_flow::clock::now() + 2 * HOUR);
    tw_flow::clock::advance(2 * HOUR); tw_flow::keeper::tick_once(&w.socket);
    assert_eq!(tw_flow::store::tasks::list(Default::default()).len(), 2);
}
