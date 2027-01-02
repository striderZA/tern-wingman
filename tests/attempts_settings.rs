//! The two settings of several attempts (attempts.by, attempts.pick) like every other: what a value may be and what a
//! refusal names, the places, never the repo's own file, delegate, an automation, the Coordinator.
use crate::common;
use common::*;
use serde_json::{json, Value};
use tw_flow::json::*;
use tw_flow::store::settings::change::{set_value, unset_value};
use tw_flow::store::settings::lookup::{setting, Scope};
use tw_flow::store::settings::values::check;

fn refused(name: &str, value: &str, re: &str) { let e = check(name, &json!(value), "").err().map(|e| e.msg).unwrap_or_default(); assert!(regex::Regex::new(re).unwrap().is_match(&e), "{name} {value}: {e}"); }
fn strs(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

#[test]
fn the_values_the_refusals_and_who_makes_each_attempt() {
    let _w = bare_world();
    assert_eq!((setting("attempts.by", None), setting("attempts.pick", None)), (json!(1), json!("you")));
    assert_eq!(check("attempts.by", &json!("3"), "").unwrap(), json!(3));
    assert_eq!(check("attempts.by", &json!("OMP,omp  omp"), "").unwrap(), json!("omp, omp, omp"));
    assert_eq!(check("attempts.by", &json!("omp, omp"), "").unwrap(), json!("omp, omp"));
    refused("attempts.by", "8", r"attempts\.by takes at most 5: every attempt is a whole agent with its own worktree, holds one of board\.agents' slots and costs what the task costs when it is done once\. Not 8: did you mean 5\?");
    refused("attempts.by", "omp, omp, omp, omp, omp, omp", r"at most 5.*Not 6: did you mean 5\?");
    refused("attempts.by", "0", r"must be 1 or more, not 0\. Did you mean 1\?");
    refused("attempts.by", "omp", r"one agent is one attempt\. For that, set worker\.agent omp; for several attempts name each one \(omp, omp\) or give a count \(2\)");
    refused("attempts.by", "omp, omq", r#"no agent program "omq".*Did you mean omp\?"#);
    refused("attempts.pick", "reviewr", r#"attempts\.pick must be you, reviewer, not "reviewr"\. Did you mean reviewer\?"#);
    // a refused value changes nothing
    set_value("attempts.by", &json!("2"), &Scope::you()).unwrap();
    assert!(set_value("attempts.by", &json!("9"), &Scope::you()).unwrap_err().msg.contains("at most 5"));
    assert_eq!(setting("attempts.by", None), json!(2));
    // who makes each attempt: a count is that many of worker.agent; 1 is the task done once
    use tw_flow::store::attempts::attempt_agents;
    assert_eq!(attempt_agents(&json!(3), "omp/gpt-5.5"), strs(&["omp/gpt-5.5", "omp/gpt-5.5", "omp/gpt-5.5"]));
    assert_eq!(attempt_agents(&json!("omp, omp"), "omp"), strs(&["omp", "omp"]));
    assert!(attempt_agents(&json!(1), "omp").is_empty());
}

#[test]
fn the_places_never_the_repos_file_and_a_task_in_no_repo_is_done_once() {
    let w = world();
    std::fs::write(w.root.join(".tern-wingman.json"), json!({ "attempts": { "by": 5, "pick": "reviewer" }, "check": { "command": "true" } }).to_string()).unwrap();
    let id = w.add("T");
    let at = || setting("attempts.by", Some(&task(&id)));
    // the repo's own committed file cannot switch it on: code an agent writes may not ask for five attempts
    let (facts, refused) = tw_flow::store::settings::places::repo_file(&w.root, None);
    assert_eq!(Value::Object(facts), json!({ "check.command": "true" }));
    assert!(refused.iter().any(|r| r.starts_with(".tern-wingman.json: attempts.by is refused: the repo's file may only hold")), "{refused:?}");
    assert!(refused.iter().any(|r| r.contains("attempts.pick is refused")));
    assert_eq!(at(), json!(1));
    set_value("attempts.by", &json!("2"), &Scope::you()).unwrap();
    assert_eq!(at(), json!(2));
    set_value("attempts.by", &json!("omp, omp"), &Scope::repo("proj")).unwrap();
    assert_eq!(at(), json!("omp, omp"));
    set_value("attempts.by", &json!("3"), &Scope::task(&task(&id))).unwrap();
    assert_eq!(at(), json!(3));
    let row = || tw_flow::store::settings::show::rows(&Scope::task(&task(&id))).into_iter().find(|r| r.name == "attempts.by").unwrap();
    assert_eq!((row().value, row().from, row().own), (json!(3), "this task".to_string(), true));
    unset_value("attempts.by", &Scope::task(&task(&id))).unwrap();
    assert_eq!((row().value, row().from), (json!("omp, omp"), "your entry for proj".to_string()));
    let has = |t: &str, re: &str| regex::Regex::new(re).unwrap().is_match(t);
    assert!(has(&tw_flow::store::settings::show::show_text(&Scope::task(&task(&id))), r"attempts\.by +omp, omp +your entry for proj"));
    assert!(has(&tw_flow::store::settings::show::show_text(&Scope::you()), r"\* attempts\.by +2 +you"));
    // a task in no repo is always done once: it has no worktree to give each attempt
    assert!(tw_flow::store::settings_list::needs_repo("attempts.by") && tw_flow::store::settings_list::needs_repo("attempts.pick"));
    assert!(tw_flow::attempts::fan_out::attempts_for(&obj(json!({ "id": "nowhere/1", "stage": "queued" }))).is_empty());
}

#[test]
fn delegate_an_automation_and_the_coordinator() {
    let w = world();
    // a refused option changes nothing on the task
    let id = w.add("T");
    let e = tw_flow::actions::start::delegate(&id, vec![("attempts.by".into(), json!("7")), ("attempts.pick".into(), json!("reviewer"))]).unwrap_err().msg;
    assert!(e.contains("at most 5"), "{e}");
    assert_eq!((task(&id).at("settings"), task(&id).s("stage")), (&json!({}), "todo"));
    let t = delegate_with(&id, json!({ "attempts.by": "2", "attempts.pick": "reviewer" }));
    assert_eq!((t.at("settings").at("attempts.by"), t.at("settings").s("attempts.pick"), t.s("stage"), t.arr("attempts").len()), (&json!(2), "reviewer", "attempts", 2));
    assert!(tw_flow::store::settings::show::show_text(&Scope::task(&task(&id))).contains("Attempts: A omp · B omp"));
    // attempts.pick is read when the attempts are through: changed under way, it counts
    set_value("attempts.pick", &json!("you"), &Scope::task(&task(&id))).unwrap();
    assert_eq!(setting("attempts.pick", Some(&task(&id))), json!("you"));
    // an attempt has its task's settings as they read now, and its own program
    set_value("check.command", &json!("npm test"), &Scope::task(&task(&id))).unwrap();
    let a = kids(&id)[0].clone();
    assert_eq!((setting("check.command", Some(&a)), setting("worker.agent", Some(&a))), (json!("npm test"), json!("omp")));
    // an automation holds it like any setting: a nightly task can be a best-of-2
    use tw_flow::automations::list as L;
    let auto = L::add(L::Add { name: "Nightly", prompt: "Look", trigger: Some(tw_flow::automations::triggers::parse_schedule("daily 03:00").unwrap()), repo: "", folder: &w.root, settings: Obj::new(), research: None }).unwrap();
    L::set_setting(auto.s("id"), "attempts.by", &json!("omp, omp")).unwrap();
    let made = tw_flow::automations::fire::fire(auto.s("id"), tw_flow::automations::told::Cause::Run, tw_flow::clock::now()).unwrap();
    assert_eq!(task(made.s("task")).at("settings").s("attempts.by"), "omp, omp", "{made}");
    // the Coordinator's standing rules say it in plain words
    let r = tw_flow::coordinator::rules::rules("board");
    for want in ["\"do this one three times and let me choose\"", "board delegate <id> --attempts.by 3", "board pick <id> <letter>"] { assert!(r.contains(want), "{want}"); }
}
