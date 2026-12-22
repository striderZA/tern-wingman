//! An automation's own settings and the task it makes: what is set on it (the settings page's edits, as the store takes
//! them), the next task has them, and a task an automation made says so and is made by the keeper's tick. The board's
//! screen of one automation is not ported: it has no board here.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::automations::fire::fire;
use tw_flow::automations::list::{self as l, Add};
use tw_flow::automations::told::Cause;
use tw_flow::automations::triggers::{parse_event, parse_schedule};
use tw_flow::json::*;
use tw_flow::store::automations::{automation, firings_of};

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
fn an_automations_settings_are_its_own_and_its_next_task_has_them() {
    let w = world();
    let a = three(&w).remove(0);
    tw_flow::store::settings::change::set_value("review.rounds", &json!(5), &tw_flow::store::settings::lookup::Scope::you()).unwrap();
    // set and unset as the settings page does them: a value of this automation's own, put back to the one rule
    l::set_setting(a.s("id"), "review.when", &json!("never")).unwrap();
    assert_eq!(automation(a.s("id")).unwrap().at("settings").s("review.when"), "never");
    // a time needs its unit: refused, and nothing changes
    let e = l::set_setting(a.s("id"), "check.timeout", &json!("20")).err().map(|e| e.msg).unwrap_or_default();
    assert!(e.contains("check.timeout is a time with a unit"), "{e}");
    assert!(automation(a.s("id")).unwrap().at("settings").at("check.timeout").is_null());
    l::set_setting(a.s("id"), "check.timeout", &json!("20m")).unwrap();
    assert_eq!(automation(a.s("id")).unwrap().at("settings").s("check.timeout"), "20m");
    assert!(tw_flow::store::tasks::list(Default::default()).is_empty(), "typed words never became a task");
    l::unset_setting(a.s("id"), "check.timeout").unwrap();
    assert!(automation(a.s("id")).unwrap().at("settings").at("check.timeout").is_null());
    l::unset_setting(a.s("id"), "merge.by").unwrap();
    assert_eq!(automation(a.s("id")).unwrap().at("settings"), &json!({ "reviewer.agent": "omp", "review.when": "never" }));
    // the next task has them as its own
    let made = fire(a.s("id"), Cause::Run, tw_flow::clock::now()).unwrap();
    assert_eq!(task(made.s("task")).at("settings"), &json!({ "reviewer.agent": "omp", "review.when": "never" }));
}

#[test]
fn a_task_an_automation_made_says_so_and_a_schedule_fires_by_the_keepers_tick() {
    let w = world();
    let t0 = tw_flow::clock::now(); tw_flow::clock::set(Some(t0));
    let a = three(&w).remove(0);
    tw_flow::keeper::tick_once(&w.socket);
    assert!(tw_flow::store::tasks::list(Default::default()).is_empty());
    tw_flow::clock::advance(2 * HOUR + 1000); tw_flow::keeper::tick_once(&w.socket);
    assert_eq!(tw_flow::store::tasks::list(Default::default()).iter().map(|t| (t.t("id"), t.t("title"), t.t("stage"))).collect::<Vec<_>>(), [("proj/1".to_string(), "Look for old dependencies".to_string(), "starting".to_string())]);
    assert_eq!(firings_of(a.s("id"))[0].s("cause"), "schedule");
    assert_eq!(task("proj/1").at("automation").s("name"), "Look for old dependencies");
    assert!(tw_flow::delegate::rules::rules(&task("proj/1")).contains("This task was made by the automation \"Look for old dependencies\""));
}
