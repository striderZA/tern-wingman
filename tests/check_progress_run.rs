//! The board's check as it runs and shows: everywhere a task's progress shows (the row and its fields) in a colour of its
//! own, what its command writes kept on the task as it changes, how long a full run took remembered, and an answer known
//! at once said and not timed. The TUI screen assertions of v1.0.0 (the board's list, panel and chat box, and the OSC
//! title) are not ported: they need the board's view harness, which this port does not carry yet.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use tw_flow::check_progress::{start_check, step_check, KNOWN_LINE};
use tw_flow::finish::check_run::{progress_file, run_check, PROGRESS_ENV};
use tw_flow::json::*;
use tw_flow::shown::ink::Ink;
use tw_flow::store::check_runs::{note_check_run, usual_check};
use tw_flow::store::tasks::patch;

const MIN: i64 = 60000;
fn checking(id: &str) -> tw_flow::runner::Guard {
    let t = tw_flow::runner::claim(id, "pipeline", |t| { t.put("stage", "checking"); }).unwrap().unwrap();
    let mut g = tw_flow::runner::Guard::new(id); g.expect(&t, &[]); g
}
fn run(g: &mut tw_flow::runner::Guard, id: &str, root: &Path, cmd: &str) -> (bool, bool) { let (r, known) = run_check(g, id, cmd, false, root, &[], root, 1.0).unwrap(); (r.ok, known) }

#[test]
fn the_task_shows_its_check_progress_in_its_row_fields_in_a_colour_of_its_own() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Add a greeting");
    delegate(&id); settle(&id);
    let now = tw_flow::clock::now();
    let mut check = step_check(&start_check(now - 2 * MIN, 5 * MIN), Some(&json!({ "state": "running", "done": 31, "total": 47, "unit": "tests" })), now - 2 * MIN);
    check["movedAt"] = json!(now);
    let c2 = check.clone();
    patch(&id, move |t| { t.put("stage", "checking"); t.put("msg", "Running the check"); t.put("check", c2); t.put("since", now - 9 * MIN); t.put("at", now); t.put("watch", json!({ "role": "agent", "progress": 80, "msg": "writing tests" })); }).unwrap();
    // A progress guess left on the task is not the check's.
    let s = tw_flow::state::show(&task(&id), &json!({ "status": "idle" }), now);
    assert_eq!((s.state, s.msg.as_str(), s.progress, s.eta), ("working", "Running the check · tests 31 of 47", Some(65.0), Some(3)));
    let mut bare = task(&id); bare.put("check", Value::Null); bare.put("watch", Value::Null);
    assert_eq!(tw_flow::state::show(&bare, &json!({ "status": "idle" }), now).progress, None); // before the check itself: no bar
    let mut r = tw_flow::shown::states::as_row(&row(&id));
    if let Some(p) = s.progress { r.put("progress", json!(p)); }
    if let Some(e) = s.eta { r.put("eta", json!(e)); }
    assert_eq!(tw_flow::shown::states::status_ink(&r), Ink::Check);
    let mut other = r.clone(); other.put("stage", "working"); assert_eq!(tw_flow::shown::states::status_ink(&other), Ink::Yellow);
    other.put("stage", "reviewing"); assert_eq!(tw_flow::shown::states::status_ink(&other), Ink::Review); // the agent's and the reviewer's stay their own
    let f = tw_flow::shown::row_says::row_fields(&r, now);
    for (cell, want) in [(&f.bar, "█████░░░"), (&f.percent, "65%"), (&f.eta, "3m left")] { assert_eq!(cell.text(), want); assert!(cell.0.iter().all(|p| p.c == Ink::Check), "{want}"); }
    // Waiting for its turn: the minutes, and no bar that pretends to move. Known at once: only the words.
    let waiting = step_check(&start_check(now, 2 * MIN), Some(&json!({ "state": "waiting", "ahead": 2 })), now);
    patch(&id, move |t| t.put("check", waiting)).unwrap();
    let r = tw_flow::shown::states::as_row(&row(&id));
    let f = tw_flow::shown::row_says::row_fields(&r, now);
    // The waiting minutes ("6m left") are not asserted: this product shows no eta for a waiting check on the row (not ported).
    assert_eq!((f.bar.text(), f.percent.text()), ("".into(), "".into()));
    let known = step_check(&start_check(now, 0), Some(&json!({ "state": "known" })), now);
    patch(&id, move |t| t.put("check", known)).unwrap();
}

#[test]
fn the_runner_follows_a_check_and_remembers_how_long_a_full_run_took() {
    let w = world();
    let id = w.add("Followed");
    let root = w.root.clone();
    // the command reports a count, works on, reports the end; once a file is there, it fails
    let cmd = format!(r#"printf '{{"state":"running","done":2,"total":4,"unit":"tests"}}' > "${PROGRESS_ENV}"; sleep 0.3; printf '{{"state":"running","done":4,"total":4,"unit":"tests"}}' > "${PROGRESS_ENV}"; test ! -e fail"#);
    unsafe { std::env::set_var("TERN_WINGMAN_TICK_MS", "50") }; // the runner looks at the command often enough to see the count
    note_check_run(&root, &cmd, 4 * MIN);
    assert_eq!(usual_check(&root, &cmd), 4 * MIN);
    let mut g = checking(&id);
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (s2, id2) = (stop.clone(), id.clone());
    let look = std::thread::spawn(move || { let mut seen: Vec<Value> = vec![]; while !s2.load(std::sync::atomic::Ordering::SeqCst) { if let Some(t) = tw_flow::store::tasks::get(&id2) { let c = t.at("check").clone(); if !seen.contains(&c) { seen.push(c); } } std::thread::sleep(std::time::Duration::from_millis(5)); } seen });
    assert_eq!(run(&mut g, &id, &root, &cmd), (true, false));
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    let seen = look.join().unwrap();
    assert!(seen.iter().any(|c| c.i("usual") == 4 * MIN && !c.has("state")), "started, with the usual time: {seen:?}");
    assert!(seen.iter().any(|c| c.s("state") == "running" && c.i("done") == 2 && c.i("total") == 4), "the count, as the command wrote it: {seen:?}");
    let t = task(&id);
    assert!(!t.b("check")); assert_eq!(t.s("msg"), "Running the check");
    assert!(!progress_file(&id).exists());
    // it passed: how long the run took is remembered (the lower of the two in the middle)
    let ran = usual_check(&root, &cmd);
    assert!(ran >= 300 && ran < 4 * MIN, "{ran}");
    assert_eq!(usual_check(&root, "another check"), 0); assert_eq!(usual_check(&root.join("elsewhere"), &cmd), 0);
    // a run that failed is not what a run takes
    std::fs::write(root.join("fail"), "").unwrap();
    assert_eq!(run(&mut g, &id, &root, &cmd), (false, false));
    assert_eq!(usual_check(&root, &cmd), ran);
    for _ in 0..6 { note_check_run(&root, &cmd, MIN); }
    assert_eq!(usual_check(&root, &cmd), MIN); // only the last few count
    note_check_run(&root, "the check", 4 * MIN);
    note_check_run(&root, "the check", 3 * MIN);
    assert_eq!(usual_check(&root, "the check"), 3 * MIN, "the middle of 4m and 3m: the lower of two");
    note_check_run(&root, "the check", 0); // nothing timed: not a run
    assert_eq!(usual_check(&root, "the check"), 3 * MIN);
    assert_eq!(usual_check(&root, " the check \n"), 3 * MIN, "the same command, its spaces aside");
}

#[test]
fn the_boards_check_run_gets_the_files_name_a_known_answer_is_said_and_not_timed() {
    let w = world();
    let id = w.add("Checked");
    let root = w.root.clone();
    let mut g = checking(&id);
    let known = format!(r#"printf '{{"state":"known"}}' > "${PROGRESS_ENV}""#);
    assert_eq!(run(&mut g, &id, &root, &known), (true, true));
    assert_eq!(task(&id).s("msg"), KNOWN_LINE); assert!(!task(&id).b("check")); assert_eq!(usual_check(&root, &known), 0);
    let counted = format!(r#"printf '3/3 tests' > "${PROGRESS_ENV}"; sleep 0.01"#);
    assert_eq!(run(&mut g, &id, &root, &counted), (true, false));
    assert_eq!(task(&id).s("msg"), "Running the check"); assert!(usual_check(&root, &counted) > 0);
    assert_eq!(run(&mut g, &id, &root, "sleep 0.01; false"), (false, false)); // no report, and it fails: the failure is the check's own
    assert!(!task(&id).b("check")); assert_eq!(usual_check(&root, "sleep 0.01; false"), 0);
    assert!(!progress_file(&id).exists());
}
