//! A task row's right-click menu: the actions of that row, with Queue it naming the delegate key and Cancel it the stop
//! key; choosing an entry selects that row first, then does what its key does.
use super::input::from_event;
use super::view;
use super::tests::board;
use crate::board::job::Job;
use crate::board::keys::Press;
use crate::board::state::Rec;
use crate::board::update::{list::relist, update, Effect, Event};
use crate::json::*;

const NOW: i64 = 1_000_000_000;

fn events(s: &mut crate::board::state::State, ev: Value) -> Vec<Effect> {
    from_event(s, &ev).into_iter().flat_map(|e| update(s, e)).collect()
}
fn ran(fx: &[Effect]) -> Vec<Job> { fx.iter().filter_map(|f| if let Effect::Run(j) = f { Some(j.clone()) } else { None }).collect() }
fn find<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    if v.pointer("/p/key").and_then(|k| k.as_str()) == Some(key) { out.push(v); }
    for c in v.get("c").and_then(|c| c.as_array()).into_iter().flatten() { find(c, key, out); }
}
/// The menu entries the row `id` offers on a right click.
fn row_menu(s: &crate::board::state::State, id: &str) -> Vec<String> {
    let v = view(s);
    let mut tables = vec![];
    find(&v["main"], "table", &mut tables);
    let rows = tables[0]["p"]["rows"].as_array().unwrap();
    let row = rows.iter().find(|r| r["id"] == id).unwrap_or_else(|| panic!("no row {id}"));
    row.get("menu").and_then(|m| m.as_array()).map(|m| m.iter().map(|x| x.as_str().unwrap().to_string()).collect()).unwrap_or_default()
}
/// A task waiting for a free slot (`board.agents` all taken): it has an agent queued, and no turn running.
fn queued(s: &mut crate::board::state::State, id: &str) {
    s.data.items.push(Rec::new(obj(json!({ "id": format!("repo/{id}"), "title": "Wait for a slot", "state": "working", "stage": "queued", "agent": "omp", "app": "omp", "queuedAt": NOW - 1000, "since": NOW - 1000, "at": NOW - 1000 }))));
    relist(s);
}

#[test]
fn a_task_rows_context_menu_offers_queue_it_and_cancel_it() {
    let mut s = board();
    // A to-do task is queued with Queue it (the delegate key), not some other name for it.
    let todo = row_menu(&s, "repo/4");
    assert!(todo.iter().any(|m| m == "Queue it"), "{todo:?}");
    assert!(!todo.iter().any(|m| m == "Put an agent on it"), "{todo:?}");
    assert!(todo.iter().any(|m| m == "Remove"), "a task with no agent still has Remove: {todo:?}");
    // A working task's stop is named Cancel it.
    let working = row_menu(&s, "repo/3");
    assert!(working.iter().any(|m| m == "Cancel it"), "{working:?}");
    assert!(!working.iter().any(|m| m == "Stop"), "{working:?}");
    // A queued task cancels from the queue rather than offering to remove it.
    queued(&mut s, "6");
    let q = row_menu(&s, "repo/6");
    assert!(q.iter().any(|m| m == "Cancel it"), "{q:?}");
    assert!(!q.iter().any(|m| m == "Remove"), "{q:?}");
}

#[test]
fn choosing_queue_it_selects_that_row_and_delegates_it() {
    let mut s = board();
    assert_eq!(s.sel, "repo/2", "another task starts selected");
    let fx = events(&mut s, json!({ "ev": "action", "id": "main.table", "act": "Queue it", "item": "repo/4" }));
    assert_eq!(s.sel, "repo/4", "the right-clicked row is selected");
    assert!(matches!(ran(&fx).as_slice(), [Job::Delegate { id, now: false, .. }] if id == "repo/4"), "{:?}", ran(&fx));
    // Ctrl+S on that row does the same.
    let mut k = board();
    k.sel = "repo/4".into();
    assert_eq!(ran(&update(&mut k, Event::Key(Press::chord("ctrl+s")))), ran(&fx));
}

#[test]
fn choosing_cancel_it_selects_that_row_and_stops_it() {
    let mut s = board();
    let fx = events(&mut s, json!({ "ev": "action", "id": "main.table", "act": "Cancel it", "item": "repo/3" }));
    assert_eq!(s.sel, "repo/3", "the right-clicked row is selected");
    assert!(matches!(ran(&fx).as_slice(), [Job::Stop { id, .. }] if id == "repo/3"), "{:?}", ran(&fx));
    // Ctrl+X on that row does the same.
    let mut k = board();
    k.sel = "repo/3".into();
    assert_eq!(ran(&update(&mut k, Event::Key(Press::chord("ctrl+x")))), ran(&fx));
}

#[test]
fn cancel_it_on_a_queued_task_stops_the_waiting_task() {
    let mut s = board();
    queued(&mut s, "6");
    let fx = events(&mut s, json!({ "ev": "action", "id": "main.table", "act": "Cancel it", "item": "repo/6" }));
    assert_eq!(s.sel, "repo/6", "the right-clicked row is selected");
    assert!(s.ask.is_none(), "cancelling a queued task does not ask to remove it");
    assert!(matches!(ran(&fx).as_slice(), [Job::Stop { id, .. }] if id == "repo/6"), "{:?}", ran(&fx));
}
