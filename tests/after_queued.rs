//! `--after` is a condition, delegate the start: a task only to wait for others stays in to do, its row saying nothing of
//! it, and never starts by itself; delegated, it is queued like a task that waits for a free slot (`Queued after PRJ-1`)
//! on the row, the panel and in `list`. The board's own screens (ratatui) are not carried here.
use crate::common;
use common::*;
use serde_json::{json, Value};
use tern_wingman::cli::{flags::parse, tasks::command};
use tw_flow::json::*;
use tw_flow::shown::states::as_row;

fn run(a: &[&str]) -> Result<(Value, String), String> { command(a[0], &parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())).map_err(|e| e.msg) }
fn housekeep(w: &World) { tw_flow::housekeeping::housekeeping(&w.socket, tw_flow::housekeeping::Force::Yes); }
/// A waiting task's place in the queue for a free slot, as the board numbers it (0: it does not wait for one).
fn queue_place(id: &str) -> i64 { let mut rows = board_rows(); tw_flow::shown::queue::number(&mut rows); rows.iter().find(|r| r.s("id") == id).map(|r| r.i("queuePlace")).unwrap_or(0) }
fn said_ink(id: &str) -> String { tw_flow::shown::row_says::sentence(&as_row(&row(id))).text() }

#[test]
fn a_task_only_to_wait_for_others_stays_in_to_do_saying_nothing_of_it_on_its_row_and_never_starts_by_itself() {
    let w = world();
    tw_flow::clock::set(Some(tw_flow::clock::now()));
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let dep = w.add("First");
    let id = w.add("Second");
    let (_, said) = run(&["add", "Third", "--repo", &w.root.display().to_string(), "--after", &dep]).unwrap();
    assert_eq!(said, "proj/3: added, it will wait for PRJ-1 to be done once it is delegated");
    run(&["after", &id, &dep]).unwrap();
    // In to do, with no word of what it is to wait for: that is only said once it is queued.
    let r = row(&id);
    assert_eq!((r.s("stage"), r.s("state"), r.s("note")), ("todo", "idle", ""));
    assert_eq!(tw_flow::shown::states::group_of(&as_row(&r)), "to do");
    assert!(!tw_flow::shown::queue::queued(&r));
    assert_eq!(said_ink(&id), "");
    // The task panel has it, to be seen and changed; `list` says it beside the title.
    assert!(run(&["list"]).unwrap().1.contains("Second  · after PRJ-1"));
    // What it is to wait for is done: it still does not start by itself, and the note goes.
    tw_flow::store::tasks::set(&dep, json!({ "stage": "done" })).unwrap();
    housekeep(&w);
    assert_eq!(task(&id).s("stage"), "todo");
    assert!(starts(&w).is_empty());
    assert_eq!(row(&id).s("note"), "");
    // Delegated now: nothing to wait for any more, so it starts at once.
    run(&["delegate", &id]).unwrap();
    let t = settle(&id);
    assert!(!["after", "queued", "todo"].contains(&t.s("stage")), "{}", t.s("stage"));
    assert_eq!(starts(&w).len(), 1);
}

#[test]
fn a_delegated_task_with_after_is_queued_like_one_that_waits_for_a_free_slot_and_starts_once_they_are_done() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.agents": 1 }), ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }, { "status": "working" }] }));
    let (busy, slot, dep) = (w.add("At work"), w.add("Waits for a slot"), w.add("Comes first"));
    let id = w.add("Comes after");
    run(&["after", &id, &dep]).unwrap();
    delegate(&busy); tw_flow::clock::advance(1000); delegate(&slot);
    // Delegated, it is not done before PRJ-3 is: queued after it.
    run(&["delegate", &id]).unwrap();
    assert_eq!(task(&id).s("stage"), "after");
    let r = as_row(&row(&id));
    assert_eq!((r.s("state"), tw_flow::shown::states::group_of(&r)), ("working", "working"));
    assert_eq!(tw_flow::shown::states::standing(&r), "queued after PRJ-3");
    assert_eq!(said_ink(&id), "Queued after PRJ-3");
    assert_eq!(tw_flow::shown::row_says::row_fields(&r, tw_flow::clock::now()).percent.text(), "", "no place: it waits for a task, not a slot");
    // The task it waits for is done and a slot frees: it starts by itself, after the one that waited for the slot.
    tw_flow::clock::advance(1000);
    tw_flow::store::tasks::set(&dep, json!({ "stage": "done" })).unwrap();
    housekeep(&w);
    assert_eq!(task(&id).s("stage"), "queued", "done, and no slot yet: it waits for one");
    assert_eq!((queue_place(&slot), queue_place(&id)), (1, 2));
    settle(&busy);
    tw_flow::actions::talk::stop(&busy).ok();
    housekeep(&w);
    settle(&slot);
    tw_flow::actions::talk::stop(&slot).ok();
    housekeep(&w);
    assert!(!["after", "queued"].contains(&settle(&id).s("stage")), "{}", task(&id).s("stage"));
}

#[test]
fn list_says_the_wait_only_of_a_task_in_to_do_never_over_what_a_started_one_says() {
    let w = world();
    let (dep, id) = (w.add("Comes first"), w.add("Comes after"));
    run(&["after", &id, &dep]).unwrap();
    assert!(run(&["list"]).unwrap().1.contains("Comes after  · after PRJ-1"));
    // You took it on yourself, before the task it waits for is done: its own words, never the wait.
    run(&["start", &id]).unwrap();
    let line = || run(&["list"]).unwrap().1.lines().find(|l| l.contains("Comes after")).unwrap_or_default().to_string();
    run(&["report", &id, "--state", "working", "--msg", "Writing the draft"]).unwrap();
    assert!(line().contains("Writing the draft") && !line().contains("after PRJ-1"), "{}", line());
    run(&["report", &id, "--state", "blocked", "--msg", "Which draft should I use?"]).unwrap();
    assert!(line().contains("Which draft should I use?") && !line().contains("after PRJ-1"), "{}", line());
}
