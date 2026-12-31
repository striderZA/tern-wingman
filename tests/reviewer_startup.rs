//! Reviewer startup and brief submission: Tern's public process list separates a supported null foreground from an
//! unavailable probe, a live omp alone is never proof the brief started a turn, one bounded extra enter round is
//! allowed while the intended process runs, and a reviewer already running with the brief is not restarted or retyped.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tw_flow::json::*;
use tw_flow::tern::cli::{Peer, TernRes};
use tw_flow::tern::Tern;

fn fast() {
    for (k, v) in [("TERN_WINGMAN_SUBMIT_MS", "15"), ("TERN_WINGMAN_POLL_MS", "5"), ("TERN_WINGMAN_PROCESS_MS", "1"),
        ("TERN_WINGMAN_CRASH_SETTLE_MS", "0"), ("TERN_WINGMAN_LAUNCH_MS", "120"), ("TERN_WINGMAN_LAUNCH_STEP_MS", "5"), ("TERN_WINGMAN_READ_MS", "0")] {
        unsafe { std::env::set_var(k, v) }
    }
}
fn work() -> Value { json!({ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }) }
fn start_reviewer(w: &World) -> usize { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).count() }
fn prompt_calls(w: &World) -> usize { calls(w).iter().filter(|c| c.starts_with("agent prompt ")).count() }
fn enter_keys(w: &World) -> usize { calls(w).iter().filter(|c| c.starts_with("agent send-keys ") && c.contains("enter")).count() }

fn review_world() -> World {
    world_with(Opts { repo: true, settings: json!({ "review.rounds": 0, "merge.pr": false }), ..Default::default() })
}
fn worker_world() -> World {
    world_with(Opts { repo: true, settings: json!({ "review.when": "never", "merge.pr": false }), ..Default::default() })
}

#[test]
fn a_live_reviewer_gets_another_enter_round_and_is_never_retyped() {
    let w = review_world();
    fast();
    w.script(json!({ "worker": [work()], "reviewer": [{ "verdict": { "meets": true, "findings": [], "text": "Fine." } }] }));
    let fake = w.peer.clone();
    let f2 = fake.clone();
    let _h = common::peer::looked(&fake, Some(Box::new(move |op, req| {
        if op == "agent.start" && req.s("name").ends_with("-r") {
            let mut s = f2.st.borrow_mut();
            s["swallow"] = json!(1); s["deaf"] = json!(3); s["foregroundAgent"] = json!(true);
        }
    })), None);
    let id = w.add("Review once");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!((start_reviewer(&w), prompt_calls(&w)), (1, 2), "one reviewer, brief typed once");
    assert!(enter_keys(&w) >= 4, "the live process got the bounded extra enter: {}", enter_keys(&w));
}

#[test]
fn a_foreground_omp_without_brief_evidence_is_not_taken_as_started_and_times_out() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.rounds": 0, "merge.pr": false, "review.timeout": "2s" }), ..Default::default() });
    fast();
    w.script(json!({ "worker": [work()], "reviewer": [{ "status": "working" }] }));
    let fake = w.peer.clone();
    let f2 = fake.clone();
    let _h = common::peer::looked(&fake, Some(Box::new(move |op, req| {
        if op == "agent.start" && req.s("name").ends_with("-r") {
            let mut s = f2.st.borrow_mut();
            s["swallow"] = json!(1); s["deaf"] = json!(99); s["foregroundAgent"] = json!(true);
        }
    })), None);
    let id = w.add("Never takes it");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    assert!(t.at("failure").s("detail").contains("review timed out after 2s"), "{}", t.at("failure"));
    assert_eq!((start_reviewer(&w), prompt_calls(&w)), (1, 2), "no duplicate reviewer and no retyped brief");
    assert!(enter_keys(&w) > 4, "the foreground process kept getting enters until the review timed out: {}", enter_keys(&w));
}

#[test]
fn live_retries_have_a_total_cap_even_with_no_review_timeout() {
    let w = review_world();
    fast();
    unsafe { std::env::set_var("TERN_WINGMAN_SUBMIT_MAX_MS", "80") }
    w.script(json!({ "worker": [work()], "reviewer": [{ "status": "working" }] }));
    let fake = w.peer.clone();
    let f2 = fake.clone();
    let _h = common::peer::looked(&fake, Some(Box::new(move |op, req| {
        if op == "agent.start" && req.s("name").ends_with("-r") {
            let mut s = f2.st.borrow_mut();
            s["swallow"] = json!(1); s["deaf"] = json!(99); s["foregroundAgent"] = json!(true);
        }
    })), None);
    let id = w.add("Capped");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    assert!(t.at("failure").s("detail").contains("the reviewer runs but has not taken its brief"), "{}", t.at("failure"));
    assert_eq!((start_reviewer(&w), prompt_calls(&w)), (1, 2), "no duplicate reviewer and no retyped brief");
}
#[test]
fn a_slow_live_reviewer_keeps_getting_enters_until_it_takes_the_brief() {
    let w = review_world();
    fast();
    w.script(json!({ "worker": [work()], "reviewer": [{ "verdict": { "meets": true, "findings": [], "text": "Fine." } }] }));
    let fake = w.peer.clone();
    let f2 = fake.clone();
    let _h = common::peer::looked(&fake, Some(Box::new(move |op, req| {
        if op == "agent.start" && req.s("name").ends_with("-r") {
            let mut s = f2.st.borrow_mut();
            s["swallow"] = json!(1); s["deaf"] = json!(10); s["foregroundAgent"] = json!(true);
        }
    })), None);
    let id = w.add("Slow start");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!((start_reviewer(&w), prompt_calls(&w)), (1, 2), "one reviewer, brief typed once");
    assert!(enter_keys(&w) >= 11, "the brief was typed once and enter retried until it was taken: {}", enter_keys(&w));
}

#[test]
fn without_a_window_a_supported_null_foreground_is_not_ready_while_an_unavailable_probe_keeps_the_old_path() {
    let w = worker_world();
    fast();
    w.patch(|s| s["noWindow"] = json!(true));
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("No process yet");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    assert!(t.at("failure").s("detail").contains("has not started in Tern's process list"), "{}", t.at("failure"));
    assert_eq!(prompt_calls(&w), 0, "nothing was typed into a pane Tern said has no process");
    drop(w);

    let w = worker_world();
    fast();
    w.patch(|s| { s["noWindow"] = json!(true); s["foregroundFails"] = json!(true); });
    w.script(json!({ "worker": [work()] }));
    let id = w.add("Unavailable probe");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(prompt_calls(&w), 1, "the old windowless path still starts the worker");
}

#[test]
fn without_a_window_the_matching_foreground_process_confirms_readiness() {
    for windows in [false, true] {
        let w = worker_world();
        fast();
        w.patch(|s| { s["noWindow"] = json!(true); s["foregroundAgent"] = json!(true); s["foregroundWindows"] = json!(windows); });
        w.script(json!({ "worker": [work()] }));
        let id = w.add("Process ready");
        delegate(&id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "approval", "windows={windows}: {}", t.at("failure"));
        assert_eq!(prompt_calls(&w), 1);
    }
}

struct After { inner: Rc<peer::FakePeer>, f: RefCell<Box<dyn FnMut(&str, &Value, &mut Value)>> }
impl Peer for After {
    fn answer(&self, op: &str, args: &[String], input: &str) -> TernRes<Value> {
        let req: Value = serde_json::from_str(input).unwrap_or(json!({}));
        let mut out = self.inner.answer(op, args, input)?;
        (self.f.borrow_mut())(op, &req, &mut out);
        Ok(out)
    }
}

#[test]
fn a_reviewer_already_running_with_its_brief_is_not_restarted_or_retyped_when_the_registry_goes_stale() {
    for windows in [false, true] {
        let w = review_world();
        fast();
        w.script(json!({ "worker": [work()], "reviewer": [{ "status": "working", "then": { "verdict": { "meets": true, "findings": [], "text": "Fine." }, "status": "done" }, "after": 25 }] }));
        let fake = w.peer.clone();
        let f2 = fake.clone();
        let started = Rc::new(Cell::new(false));
        let st = started.clone();
        let stale = Rc::new(Cell::new(false));
        let sl = stale.clone();
        let peer = Rc::new(After {
            inner: fake,
            f: RefCell::new(Box::new(move |op, req, out| {
                if op == "agent.start" && req.s("name").ends_with("-r") {
                    let mut s = f2.st.borrow_mut();
                    s["saves"] = json!(true); s["foregroundAgent"] = json!(true); s["foregroundWindows"] = json!(windows);
                    st.set(true);
                }
                if op == "agent.prompt" && started.get() { sl.set(true); }
                if op == "agent.get" && stale.get() { *out = json!({ "agent": Value::Null }); }
            })),
        });
        tw_flow::tern::cli::set_fake(Some(peer));
        let id = w.add("Already running");
        delegate(&id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "approval", "windows={windows}: {}", t.at("failure"));
        assert_eq!((start_reviewer(&w), prompt_calls(&w)), (1, 2), "windows={windows}: the already running reviewer was not duplicated or retyped");
    }
}

struct Before { inner: Rc<peer::FakePeer>, f: RefCell<Box<dyn FnMut(&str, &Value, &mut Option<TernRes<Value>>)>> }
impl Peer for Before {
    fn answer(&self, op: &str, args: &[String], input: &str) -> TernRes<Value> {
        let req: Value = serde_json::from_str(input).unwrap_or(json!({}));
        let mut over = None;
        (self.f.borrow_mut())(op, &req, &mut over);
        if let Some(r) = over { return r; }
        self.inner.answer(op, args, input)
    }
}
fn start_probe(w: &World, first: TernRes<Value>) -> (Tern, String, Rc<Cell<i64>>) {
    let api = Tern::new(None);
    let ws = api.workspace_create(&w.root.display().to_string(), "T", &[]).unwrap();
    let pane = ws.at("root_pane").t("pane_id");
    let fake = w.peer.clone();
    let starts = Rc::new(Cell::new(0i64));
    let s2 = starts.clone();
    let first = std::cell::RefCell::new(Some(first));
    let b = Rc::new(Before { inner: fake, f: RefCell::new(Box::new(move |op, _req, out| {
        if op == "agent.start" {
            s2.set(s2.get() + 1);
            if let Some(e) = first.borrow_mut().take() { *out = Some(e); }
        }
    })) });
    tw_flow::tern::cli::set_fake(Some(b));
    (api, pane, starts)
}
#[test]
fn a_timed_out_start_is_not_retried_hookless_or_launched_twice() {
    let w = worker_world();
    fast();
    let (api, pane, starts) = start_probe(&w, Err(tw_flow::tern::cli::err("timeout", "the Tern window timed out")));
    let (hook, plain) = (vec!["-e".to_string(), "hook.ts".into()], vec!["plain".to_string()]);
    let mut args = tw_flow::delegate::ready::Args { with_hook: &hook, plain: &plain, hooked: true };
    let e = tw_flow::delegate::ready::start_once(&api, "tw-1", "omp", &pane, &mut args, false).unwrap_err();
    assert!(e.msg.contains("timed out"), "{}", e.msg);
    assert_eq!(starts.get(), 1, "a timeout must not be retried without the hook or launch a second copy");
}
#[test]
fn a_hook_refusal_with_no_live_process_retries_once_without_the_hook() {
    let w = worker_world();
    fast();
    let (api, pane, starts) = start_probe(&w, Err(tw_flow::tern::cli::err("agent_start_failed", "hook refused")));
    let (hook, plain) = (vec!["-e".to_string(), "hook.ts".into()], vec!["plain".to_string()]);
    let mut args = tw_flow::delegate::ready::Args { with_hook: &hook, plain: &plain, hooked: true };
    let (reply, picked) = tw_flow::delegate::ready::start_once(&api, "tw-1", "omp", &pane, &mut args, false).unwrap();
    assert_eq!(reply, tw_flow::delegate::ready::Reply::Up);
    assert_eq!(picked, plain);
    assert_eq!((starts.get(), args.hooked), (2, false), "one hook launch refused, one plain launch");
}
