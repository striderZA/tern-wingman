//! A waiting task from the command line: `after` sets, shows and drops a wait, stop stops the waiting, a task with an agent
//! on it cannot be made to wait, and starting it early (`delegate --now`) is what the board's key did; the board's
//! prompt and rows are not carried here (no ratatui harness in this port).
use crate::common;
use common::*;
use serde_json::{json, Value};
use tern_wingman::cli::{flags::parse, tasks::command};
use tw_flow::json::*;

fn run(a: &[&str]) -> Result<(Value, String), String> { command(a[0], &parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())).map_err(|e| e.msg) }

#[test]
fn starting_a_waiting_task_early_is_asked_for_by_you_and_told_to_its_agent() {
    let w = world();
    w.script(json!({ "worker": [step(1)] }));
    let dep = w.add("Change the skill");
    let id = w.add("Take it in");
    run(&["delegate", &id, "--after", &dep]).unwrap();
    // Waiting: no agent until it is started early, or the other is done.
    assert_eq!(task(&id).s("stage"), "after");
    assert!(starts(&w).is_empty());
    run(&["delegate", &id, "--now"]).unwrap();
    let t = settle(&id);
    assert!(!["after", "queued"].contains(&t.s("stage")), "{}", t.s("stage"));
    assert!(t.b("afterEarly"));
    let told = prompts(&w, t.at("link").s("pane")).join("\n");
    assert!(told.contains("the human started it before they all were") && told.contains("- PRJ-1 \"Change the skill\" (repo proj): not done yet."), "{told}");
}

#[test]
fn after_sets_shows_and_drops_a_wait_and_stop_stops_the_waiting() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let dep = w.add("First");
    let id = w.add("Second");
    assert_eq!(run(&["after", &id]).unwrap().1, format!("{id}: waits for nothing"));
    // On a task nobody delegated yet: kept for when it is.
    assert_eq!(run(&["after", &id, &dep]).unwrap().1, format!("{id}: is to wait for {}, from when it is delegated", short(&dep)));
    assert_eq!(task(&id).s("stage"), "todo");
    assert_eq!(run(&["delegate", &id]).unwrap().1, format!("{id}: delegated, it is queued after {} and starts by itself once that is done", short(&dep)));
    // Stop stops the waiting; what it is to wait for stays, for the next delegation.
    tw_flow::actions::talk::stop(&id).unwrap();
    assert_eq!((task(&id).s("stage"), task(&id).at("after").clone()), ("todo".into(), json!([dep])));
    run(&["delegate", &id]).unwrap();
    assert_eq!(task(&id).s("stage"), "after");
    // Dropped: it starts at once.
    assert_eq!(run(&["after", &id, "--clear"]).unwrap().1, format!("{id}: waits for nothing, so it starts now"));
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working");
    assert!(!t.has("after") && !t.has("afterDone"));
    // A task an agent is on cannot be made to wait.
    let e = run(&["after", &id, &dep]).unwrap_err();
    assert!(e.contains("already has an agent on it"), "{e}");
    // Waiting for one that is done already: it starts at once, told what that did.
    tw_flow::store::tasks::set(&dep, json!({ "stage": "done", "summary": "Made the first part." })).unwrap();
    let third = w.add("Third");
    assert_eq!(run(&["delegate", &third, "--after", &dep]).unwrap().1, format!("{third}: started, an agent is on it"));
    let t = settle(&third);
    let told = prompts(&w, t.at("link").s("pane")).join("\n");
    assert!(told.contains("- PRJ-1 \"First\" (repo proj): done. Its closing note:\n    Made the first part."), "{told}");
}

#[test]
fn stopping_a_task_that_waits_tells_the_tasks_that_wait_for_it_that_it_was_stopped() {
    let w = world();
    let a = w.add("A");
    let b = w.add("B");
    let c = w.add("C");
    run(&["delegate", &b, "--after", &a]).unwrap();
    run(&["delegate", &c, "--after", &b]).unwrap();
    tw_flow::actions::talk::stop(&b).unwrap();
    assert_eq!(task(&b).s("stage"), "todo");
    tw_flow::housekeeping::housekeeping(&w.socket, tw_flow::housekeeping::Force::Yes);
    let t = task(&c);
    assert_eq!((t.s("stage"), t.s("afterBlocked")), ("after", "PRJ-2 was stopped"));
    assert_eq!(tw_flow::notify::event_of(&t), "needs you");
    // Delegated again, it waits once more, and so does the one after it.
    run(&["delegate", &b]).unwrap();
    tw_flow::housekeeping::housekeeping(&w.socket, tw_flow::housekeeping::Force::Yes);
    assert_eq!((task(&c).s("msg"), task(&c).at("afterBlocked").clone()), ("queued after PRJ-2".into(), Value::Null));
}

#[test]
fn each_attempt_of_a_task_that_waited_is_told_what_came_before_it() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let dep = w.add("First");
    tw_flow::store::tasks::set(&dep, json!({ "stage": "done", "summary": "Made the first part.", "mergeCommit": "abc1234" })).unwrap();
    let id = w.add("Second");
    run(&["delegate", &id, "--after", &dep, "--attempts.by", "2"]).unwrap();
    let t = settle_all(&id);
    assert_eq!(kids(&id).len(), 2, "{}", t.s("stage"));
    for k in kids(&id) {
        assert_eq!(k.at("afterDone"), task(&id).at("afterDone"));
        let told = prompts(&w, k.at("link").s("pane")).join("\n");
        assert!(told.contains("- PRJ-1 \"First\" (repo proj): done, its work merged, merge commit abc1234. Its closing note:\n    Made the first part."), "{}: {told}", k.s("id"));
    }
}
