//! A message an agent took in the middle of a long turn: delivered, even found only when it rests, and never retried
//! as "not started" while its session lives; one only queued is not delivered; and an agent that exits with typed text
//! not taken is not started with the text kept, whatever late report of its old turn comes in.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tw_flow::json::*;
use tw_flow::submit::{NOT_STARTED, TRIES};

fn waits(ready: i64, submit: i64) { unsafe { std::env::set_var("TERN_WINGMAN_READY_MS", ready.to_string()); std::env::set_var("TERN_WINGMAN_SUBMIT_MS", submit.to_string()); } }
fn pass(w: &World) { tw_flow::housekeeping::housekeeping(&w.socket, tw_flow::housekeeping::Force::Yes); }
fn count(w: &World, re: &str) -> usize { let r = regex::Regex::new(re).unwrap(); calls(w).iter().filter(|c| r.is_match(c)).count() }
fn the_agent(w: &World, id: &str) -> Value { agent_of(w, task(id).at("link").s("pane")) }
fn said_times(w: &World, id: &str, words: &str) -> usize { the_agent(w, id).arr("prompts").iter().filter(|x| text(x).contains(words)).count() }
fn drain() { flush(); tw_flow::runner::drain_jobs(&|job, id, extra| { tw_flow::jobs::run_job(job, id, extra); flush(); }); }
fn tell(id: &str, words: &str) { tw_flow::actions::talk::tell(id, words, false).unwrap(); }
fn first_agent(w: &World, f: impl FnOnce(&mut Value)) { w.patch(|s| { if let Some(p) = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.at("agent").is_object()) { f(&mut p["agent"]); } }); }
fn rests(w: &World) { w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); if let Some(p) = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.at("agent").is_object()) { p["agent"]["status"] = json!("idle"); p["agent"]["seq"] = json!(seq); p["agent"]["completion"] = json!(seq); } }); }
/// The agent's note, written after its turn was armed (as `flush` writes notes: never in the same moment).
fn note(id: &str, words: &str) {
    let f = tw_flow::flow::task::note_file(&task(id)); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(&f, words).unwrap();
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_millis((tw_flow::clock::now().max(task(id).i("armedAt")) + 2000) as u64);
    std::fs::File::options().write(true).open(&f).unwrap().set_modified(at).unwrap();
}
/// A task whose agent is at work on its first turn, in a world that reviews nothing.
fn long_turn(title: &str) -> (World, String) {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    waits(60000, 0);
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }, { "status": "working" }] }));
    let id = w.add(title);
    delegate(&id);
    settle(&id);
    (w, id)
}
/// What omp saves when it takes, in the middle of a turn, a message typed while it worked: a user message line, after
/// the queue's own lines (which do not count as taken). Then more than a megabyte of the turn's own work.
fn took_mid_turn(w: &World, id: &str, said: &str) -> PathBuf {
    let file = w.base.join(format!("conversation-{}.jsonl", task(id).i("n")));
    let at = tw_flow::clock::iso(tw_flow::clock::now());
    let work = json!({ "type": "message", "timestamp": at, "message": { "role": "toolResult", "content": [{ "type": "text", "text": "x".repeat(64 * 1024) }] } }).to_string();
    let mut lines = vec![json!({ "type": "queue-operation", "operation": "enqueue", "timestamp": at, "content": said }).to_string(), json!({ "type": "queue-operation", "operation": "remove", "timestamp": at, "content": said }).to_string(),
        json!({ "type": "message", "timestamp": at, "message": { "role": "user", "content": [{ "type": "text", "text": said }] } }).to_string()];
    lines.extend(std::iter::repeat_n(work.clone(), (1200 * 1024usize).div_ceil(work.len())));
    lines.push(json!({ "type": "message", "timestamp": at, "message": { "role": "assistant", "content": [{ "type": "text", "text": "All of it is done." }], "stopReason": "stop" } }).to_string());
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    tw_flow::store::tasks::patch(id, |t| { t.put("transcript", file.display().to_string()); }).unwrap();
    first_agent(w, |a| a["box"] = Value::Null); // the program took it out of its box
    file
}

#[test]
fn a_message_taken_in_the_middle_of_a_long_turn_is_delivered_and_no_enter_is_pressed() {
    let (w, id) = long_turn("Long turn");
    w.patch(|s| s["swallow"] = json!(1)); // the counters do not move for a message a busy program queues
    tell(&id, "ONE MORE THING while you are at it");
    pass(&w);
    assert!(task(&id).at("sent").b("busy"));
    took_mid_turn(&w, &id, &task(&id).at("sent").t("text"));
    // Counted as delivered the moment the agent takes it, while it still works.
    for _ in 0..2 { pass(&w); }
    assert_eq!((task(&id).t("stage"), task(&id).at("sent").is_null()), ("working".into(), true));
    // Its turn ends, far later in its conversation than the board reads for an ending: that turn is the answer.
    note(&id, "All of it is done.");
    rests(&w);
    for _ in 0..(TRIES + 3) { pass(&w); settle(&id); }
    let c = task(&id);
    assert_ne!(row(&id).s("note"), NOT_STARTED);
    assert!(!c.b("unsent") && c.at("failure").s("stage") != "send", "{}", c.at("failure"));
    assert_eq!((count(&w, r"^agent send-keys .* enter$"), count(&w, r"^agent start")), (0, 1));
    assert_eq!(c.s("stage"), "done", "{}", c.s("msg"));
}

#[test]
fn a_message_taken_mid_turn_and_found_only_when_the_agent_rests_is_delivered_one_only_queued_is_not() {
    let (w, id) = long_turn("Long turn, board closed");
    w.patch(|s| s["swallow"] = json!(1));
    tell(&id, "SAID WITH NOBODY LOOKING");
    let said = task(&id).at("sent").t("text");
    let mark = task(&id).at("sent").clone();
    let cwd = tw_flow::store::repos::cwd_of(&task(&id));
    // Only queued so far: the program has the words, but has not read them. That is not delivered.
    let file = w.base.join("queued.jsonl");
    std::fs::write(&file, json!({ "type": "queue-operation", "operation": "enqueue", "timestamp": tw_flow::clock::iso(tw_flow::clock::now()), "content": said }).to_string() + "\n").unwrap();
    assert_eq!(tw_flow::submit::shown("omp", Some(&file), "", &cwd, &mark, &said), Some(false));
    let conv = took_mid_turn(&w, &id, &said);
    assert_eq!(tw_flow::submit::shown("omp", Some(Path::new(&conv)), "", &cwd, &mark, &said), Some(true), "more than a megabyte back from the end, past what one look at an ending reads");
    note(&id, "Done, with the addition.");
    rests(&w);
    for _ in 0..(TRIES + 3) { pass(&w); settle(&id); }
    assert_eq!(task(&id).s("stage"), "done", "{}", task(&id).s("msg"));
    assert_eq!(count(&w, r"^agent send-keys .* enter$"), 0);
}

#[test]
fn retry_on_not_started_never_restarts_a_session_that_is_alive_and_took_the_text() {
    let (w, id) = long_turn("Wrongly not started");
    // As an older board left it: the text was taken, the turn's work is done and saved, and the task says not started.
    w.patch(|s| s["swallow"] = json!(1));
    tell(&id, "TAKEN ALL ALONG");
    let said = task(&id).at("sent").t("text");
    took_mid_turn(&w, &id, &said);
    note(&id, "Done long ago.");
    rests(&w);
    // The record is an older board's: it holds the moment the agent came to rest, a minute after it took the words.
    let later = tw_flow::clock::now() + 60000;
    let patch = tw_flow::store::failures::failure_patch(&obj(json!({ "stage": "send", "title": "The agent has not started on its instructions", "detail": "", "next": "" })));
    tw_flow::store::tasks::patch(&id, |c| { c.put("unsent", json!({ "text": said, "first": false, "at": later })); c.put("sent", Value::Null); c.put("stage", "failed"); c.put("msg", NOT_STARTED); for (k, v) in patch { c.insert(k, v); } }).unwrap();
    let pid = the_agent(&w, &id).i("pid");
    let quits = count(&w, r"^agent\.quit");
    let out = tw_flow::actions::finish_line::retry(&id).unwrap().msg;
    assert!(out.contains("its agent had taken the text"), "{out}");
    let t = task(&id);
    assert_eq!((t.t("stage"), t.at("unsent").is_null(), t.at("failure").is_null()), ("working".into(), true, true));
    assert!(tw_flow::runner::JOBS.with(|j| j.borrow().is_empty()), "no restart was asked for");
    assert_eq!((the_agent(&w, &id).i("pid"), count(&w, r"^agent\.quit")), (pid, quits));
    settle(&id);
    assert_eq!(count(&w, r"^agent start"), 1, "the one program, start to end");
    assert_eq!(task(&id).s("stage"), "done", "{}", task(&id).s("msg"));
    // What the board writes down is when the text was typed: only words standing since then count, and words the
    // program never took still get it started again.
    let t = task(&id);
    let with = |unsent: Value, started: Option<i64>| { let mut x = obj(json!({ "agent": "omp", "transcript": t.at("transcript"), "unsent": unsent })); if let Some(s) = started { x.put("startedAgentAt", s); } tw_flow::submit::took_after_all(&x) };
    assert_eq!(with(json!({ "text": said, "at": tw_flow::clock::now() + 60000, "typed": true }), None), Some(false));
    assert_eq!(with(json!({ "text": said, "at": tw_flow::clock::now() - 60000, "typed": true }), None), Some(true));
    assert_eq!(with(json!({ "text": "NEVER SAID TO IT AT ALL", "at": tw_flow::clock::now() }), Some(1)), Some(false));
}

#[test]
fn an_agent_that_exits_with_typed_text_not_taken_is_not_started_and_a_late_report_finishes_nothing() {
    let (w, id) = long_turn("Exits");
    // Its own report that a turn ended, as its hook leaves it: arriving late, after everything below.
    let report = || {
        tw_flow::store::tasks::patch(&id, |c| { let n = c.i("eventSeq") + 1; c.put("eventSeq", n); let mut ev = tw_flow::store::marks::pending_events(c); ev.push(json!({ "at": tw_flow::clock::now(), "role": "agent", "round": 0, "session": c.t("session"), "file": "", "error": "", "side": false, "n": n })); c.put("events", ev); }).unwrap();
        tw_flow::runner::spawn_runner("finish", &id, &[]);
        drain();
    };
    let exits = |w: &World| w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { p["agent"] = Value::Null; } });
    // Told not started (every enter refused), then its program exits, then the old turn's report comes in.
    w.patch(|s| { s["swallow"] = json!(1); s["deaf"] = json!(99); });
    tell(&id, "LEFT IN THE BOX");
    rests(&w);
    for _ in 0..(TRIES + 3) { pass(&w); settle(&id); }
    assert_eq!(task(&id).s("stage"), "failed");
    exits(&w);
    report();
    for _ in 0..3 { pass(&w); settle(&id); }
    assert_eq!((task(&id).t("stage"), row(&id).t("note")), ("failed".into(), NOT_STARTED.to_string()));
    assert!(task(&id).at("unsent").s("text").contains("LEFT IN THE BOX"));
    // Retry starts a program again and hands it the text; a message typed into that one, which then exits before
    // taking it, ends the same way without a single enter having been refused.
    w.patch(|s| s["deaf"] = json!(0));
    tw_flow::actions::finish_line::retry(&id).unwrap();
    settle(&id);
    assert_eq!(said_times(&w, &id, "LEFT IN THE BOX"), 1);
    w.patch(|s| s["swallow"] = json!(1));
    tell(&id, "GONE WITH IT");
    exits(&w);
    report();
    for _ in 0..3 { pass(&w); settle(&id); }
    assert_eq!((task(&id).t("stage"), row(&id).t("note")), ("failed".into(), NOT_STARTED.to_string()));
    assert!(task(&id).at("unsent").s("text").contains("GONE WITH IT"));
    assert!(task(&id).at("failure").s("detail").contains("program ended before it started on it"), "{}", task(&id).at("failure"));
    tw_flow::actions::finish_line::retry(&id).unwrap();
    settle(&id);
    assert_eq!(said_times(&w, &id, "GONE WITH IT"), 1);
}
