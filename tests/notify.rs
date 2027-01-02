//! The board.notify setting: a task that needs you, is ready to approve or failed runs your command, once per event;
//! `none`, the built-in value, does nothing. The bell on an open board is tested where the board's update is
//! (crates/board/src/board/update/tests.rs).
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::json::*;
use tw_flow::notify::event_of;
use tw_flow::store::settings::change::{set_value, unset_value};
use tw_flow::store::settings::lookup::{setting, Scope};
use tw_flow::store::tasks::{update, Change};

fn pass() { tw_flow::housekeeping::housekeeping("default", tw_flow::housekeeping::Force::Yes); }
thread_local! { static RAN: std::cell::RefCell<Vec<(String, Vec<String>)>> = const { std::cell::RefCell::new(vec![]) }; }
/// The jobs so far run, as `settle` does; a command for an event (a detached command is a job of its own in a test) is
/// kept, not run.
fn drain() { tw_flow::runner::drain_jobs(&|job, id, extra| { if job == "notify" { RAN.with(|r| r.borrow_mut().push((id.to_string(), extra.to_vec()))); } else { tw_flow::jobs::run_job(job, id, extra); } }); }
/// The commands run so far: (command, its environment).
fn ran() -> Vec<(String, Vec<String>)> { drain(); RAN.with(|r| r.borrow().clone()) }
fn put(id: &str, f: impl FnOnce(&mut Obj)) { update(id, |t| { f(t); Ok(Change::Write) }).unwrap(); tw_flow::clock::advance(10); }

#[test]
fn board_notify_what_counts_as_an_event_and_none_bell_or_a_command_as_its_value() {
    let _w = bare_world();
    assert_eq!(setting("board.notify", None), json!("none"));
    for (stage, event) in [("asks", "needs you"), ("reviewneeds", "needs you"), ("failed", "failed"), ("nosummary", "failed"), ("approval", "ready to approve"), ("working", ""), ("todo", ""), ("done", ""), ("merging", "")] {
        assert_eq!(event_of(&obj(json!({ "id": "p/1", "stage": stage }))), event, "{stage}");
    }
    assert_eq!(event_of(&obj(json!({ "id": "p/1", "stage": "approval", "prFailure": { "title": "x" } }))), "needs you");
    assert_eq!(event_of(&obj(json!({ "id": "p/1", "stage": "failed", "archivedAt": 1 }))), "");
    assert_eq!(set_value("board.notify", &json!("Bell"), &Scope::you()).unwrap().value, json!("bell"));
    assert_eq!(set_value("board.notify", &json!("notify-send \"$TERN_WINGMAN_TITLE\""), &Scope::you()).unwrap().value, json!("notify-send \"$TERN_WINGMAN_TITLE\""));
    assert_eq!(unset_value("board.notify", &Scope::you()).unwrap().value, json!("none"));
    let t = obj(json!({ "id": "proj/1" }));
    let e = set_value("board.notify", &json!("bell"), &Scope::task(&t)).unwrap_err().msg;
    assert!(e.contains("board.notify is a board setting: it is yours only"), "{e}");
}

/// The repo sidebar and its tab marks, as serve reads them on each beat: the projection and the titles, from this home's
/// tasks. They only read the tasks; a refresh must not change a task or run a command.
fn sidebar_refresh() {
    let rows = tw_flow::shown::states::rows(true);
    let _ = tw_board::view::sidebar::projection(rows.iter(), |_| tw_board::view::sidebar::Live { pane: None, omp: None });
    let _ = tw_board::view::sidebar::tab_titles(rows.iter(), |_| None);
}

#[test]
fn the_sidebar_refresh_sends_no_notice_and_a_transition_still_sends_its_one() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "board.notify": "tell-me" }), ..Default::default() });
    let id = w.add("Needs a look");
    pass();
    assert!(ran().is_empty(), "a task that needs nobody runs nothing");
    // The sidebar is mounted and refreshed on each beat, with nothing changed: still no command, and no change to the task.
    let before = task(&id);
    for _ in 0..3 { sidebar_refresh(); pass(); }
    assert_eq!(task(&id), before, "the sidebar refresh writes nothing");
    assert!(ran().is_empty(), "a mount or refresh sends no notification");
    // A transition that needs you: the command runs once, however often the sidebar and the board look afterwards.
    put(&id, |t| { t.put("stage", "asks"); t.put("kind", "question"); });
    for _ in 0..3 { sidebar_refresh(); pass(); }
    let got = ran();
    assert_eq!(got.len(), 1, "one notification for the transition, not one per refresh");
    assert_eq!(got[0].1[2], "TERN_WINGMAN_EVENT=needs you");
}

#[test]
fn board_notify_a_command_runs_once_per_event_with_the_task_s_id_title_and_what_happened() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "board.notify": "tell-me" }), ..Default::default() });
    w.script(json!({ "worker": [step(1)] }));
    let id = w.add("Ready soon");
    delegate(&id);
    for _ in 0..12 { drain(); let t = task(&id); if t.at("link").b("pane") { on_pane(&w, t.at("link").s("pane")); } if t.s("stage") == "approval" { break; } }
    assert_eq!(task(&id).s("stage"), "approval", "{}", task(&id).at("failure"));
    tw_flow::clock::set(Some(tw_flow::clock::now()));
    pass(); pass();
    let mut env = vec![format!("TERN_WINGMAN_ID={id}"), "TERN_WINGMAN_TITLE=Ready soon".to_string(), "TERN_WINGMAN_EVENT=ready to approve".to_string()];
    assert_eq!(ran(), vec![("tell-me".to_string(), env.clone())]); // once, however often the board looks
    put(&id, |t| { t.put("stage", "failed"); t.put("msg", "Check failed"); });
    pass(); pass();
    let events: Vec<String> = ran().iter().map(|(_, e)| e[2].clone()).collect();
    env[2] = "TERN_WINGMAN_EVENT=failed".into();
    assert_eq!(events, vec!["TERN_WINGMAN_EVENT=ready to approve".to_string(), env[2].clone()]);
    put(&id, |t| { t.put("stage", "working"); }); pass();
    assert!(task(&id).at("notice").is_null()); // nothing to tell: and the next event is new again
    put(&id, |t| { t.put("stage", "approval"); }); pass();
    assert_eq!(ran().len(), 3);
    // `bell` and `none` run no command.
    set_value("board.notify", &json!("bell"), &Scope::you()).unwrap();
    put(&id, |t| { t.put("stage", "asks"); t.put("kind", "question"); }); pass();
    set_value("board.notify", &json!("none"), &Scope::you()).unwrap();
    put(&id, |t| { t.put("stage", "failed"); }); pass();
    assert_eq!(ran().len(), 3);
}
