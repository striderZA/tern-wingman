//! Reviewer verdict-boundary recovery, extended (WNG-77): a delayed or stale verdict from an earlier attempt is
//! ignored rather than processed, merged or counted as a round; a verdict written before an exit is processed once
//! and merges once; a confirmed crash before the verdict still resumes the same session once and processes the
//! current verdict once. Existing coverage stays in `crash_reviewer.rs`.
use crate::common::*;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tw_flow::json::*;
use tw_flow::store::reviews::{review_history, review_round};
use tw_flow::tern::cli::{Peer, TernRes};

const SET: &str = "worker.crashRecovery";
struct Platform;
impl Platform {
    fn set(on: bool) -> Self { tw_flow::hook::crash::set_platform_verified(Some(on)); Platform }
}
impl Drop for Platform { fn drop(&mut self) { tw_flow::hook::crash::set_platform_verified(None); } }
fn settle_ms(ms: i64) { unsafe { std::env::set_var("TERN_WINGMAN_CRASH_SETTLE_MS", ms.to_string()) } }
fn work(n: i64) -> Value { json!({ "files": { "f.txt": format!("{n}\n") }, "commit": format!("v{n}"), "note": format!("Did v{n}.") }) }
fn reviewer_starts(w: &World) -> usize { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).count() }
fn prompt_calls(w: &World) -> usize { calls(w).iter().filter(|c| c.starts_with("agent prompt ")).count() }
fn resume_starts(w: &World) -> Vec<String> { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c) && c.contains("--resume")).cloned().collect() }
fn has_resume(req: &Value) -> bool { req.at("args").as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some("--resume"))) }
fn stale_verdict(meets: bool, text: &str) -> Value { json!({ "commit": "deadbeef0123", "meets": meets, "text": text, "findings": [] }) }
/// Writes a verdict as a reviewer does, naming the worktree's current head unless the verdict names a commit itself.
fn write_verdict(id: &str, v: &Value) {
    let t = task(id);
    let head = git(std::path::Path::new(&t.s("worktree")), &["rev-parse", "HEAD"]);
    let mut v = v.clone();
    if v.s("commit") == "HEAD" { v["commit"] = json!(head); }
    let dir = tw_flow::flow::task::review_dir(&t);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("verdict.json"), v.to_string()).unwrap();
}
fn briefed(fake: &Rc<peer::FakePeer>, pane: &str) -> bool { fake.st.borrow().arr("calls").iter().any(|c| text(c).starts_with(&format!("agent prompt {pane} "))) }

/// The fake Tern peer with a look before and after each answer, so a test can act while a review runs.
struct Hooked { inner: Rc<peer::FakePeer>, after: RefCell<Option<Box<dyn FnMut(&str, &Value, &TernRes<Value>)>>>, busy: Cell<bool> }
impl Peer for Hooked {
    fn answer(&self, op: &str, args: &[String], input: &str) -> TernRes<Value> {
        let req: Value = serde_json::from_str(input).unwrap_or(json!({}));
        let out = self.inner.answer(op, args, input);
        if !self.busy.get() {
            self.busy.set(true);
            if let Some(f) = self.after.borrow_mut().as_mut() { f(op, &req, &out); }
            self.busy.set(false);
        }
        out
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.inner.kids(pid) }
    fn alive(&self, pid: i64) -> Option<bool> { self.inner.alive(pid) }
    fn wired_to(&self, pid: i64, group: &[i64]) -> Option<bool> { self.inner.wired_to(pid, group) }
    fn wiring(&self, pid: i64, group: &[i64]) -> tw_flow::tern::procs::Wiring { self.inner.wiring(pid, group) }
    fn command(&self, pid: i64) -> Option<String> { self.inner.command(pid) }
    fn kill(&self, pid: i64) { self.inner.kill(pid); }
}
fn hooked(w: &World, after: Box<dyn FnMut(&str, &Value, &TernRes<Value>)>) -> Rc<Hooked> {
    Rc::new(Hooked { inner: w.peer.clone(), after: RefCell::new(Some(after)), busy: Cell::new(false) })
}

#[test]
fn a_delayed_verdict_from_the_round_before_is_ignored_while_the_next_reviewer_works() {
    let w = world_with(Opts { repo: true, settings: json!({ SET: true, "merge.by": "itself", "review.rounds": 1 }), ..Default::default() });
    let crit = json!([{ "severity": "critical", "subject": "Wrong output", "where": "f.txt", "proof": "ran it" }]);
    w.script(json!({
        "worker": [work(1), work(2)],
        "reviewer": [
            { "verdict": { "meets": true, "text": "Round one failed.", "findings": crit } },
            { "status": "working", "then": { "verdict": { "meets": true, "text": "Round two pass.", "findings": [] } }, "after": 4 }
        ]
    }));
    let _p = Platform::set(true);
    let id = w.add("Delayed round-one verdict");
    let h = hooked(&w, {
        let (id2, fake, fired) = (id.clone(), w.peer.clone(), Rc::new(Cell::new(false)));
        Box::new(move |op: &str, _req: &Value, out: &TernRes<Value>| {
            if op != "agent.get" || fired.get() { return; }
            let Some(v) = out.as_ref().ok() else { return };
            if !v.at("agent").is_object() || v.at("agent").s("agent_status") != "working" { return; }
            let t = task(&id2);
            let pane = t.at("link").at("reviewer").t("pane");
            if t.i("reviewRound") != 2 || t.s("stage") != "reviewing" || v.at("agent").t("pane_id") != pane || !briefed(&fake, &pane) { return; }
            fired.set(true);
            write_verdict(&id2, &stale_verdict(true, "Stale round-one pass."));
        })
    });
    tw_flow::tern::cli::set_fake(Some(h));
    delegate(&id);
    let t = settle(&id);
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    let hist = review_history(&t);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(read(&w.root.join("f.txt")), "2\n", "merged once after the round-two verdict");
    assert_eq!((review_round(&t), t.i("reviewRounds")), (2, 1));
    assert_eq!(hist.len(), 2, "{hist:?}");
    assert_eq!((hist[0].at("pass").clone(), hist[0].s("text")), (json!(false), "Round one failed.".into()));
    assert_eq!((hist[1].at("pass").clone(), hist[1].s("text")), (json!(true), "Round two pass.".into()));
    assert_eq!(t.at("review").s("text"), "Round two pass.");
    assert!(hist.iter().all(|e| e.s("text") != "Stale round-one pass."), "the stale verdict is never processed");
    assert_eq!(reviewer_starts(&w), 2, "one reviewer per round, no restart");
    assert!(resume_starts(&w).is_empty(), "no crash, no resume");
    assert_eq!(prompt_calls(&w), 4, "two worker prompts and two reviewer briefs");
}

#[test]
fn a_stale_verdict_in_the_settle_window_is_ignored_and_one_resume_processes_the_current_verdict_once() {
    let w = world_with(Opts { repo: true, settings: json!({ SET: true, "merge.by": "itself" }), ..Default::default() });
    w.script(json!({ "worker": [work(1)], "reviewer": [{ "status": "working", "ends": { "stopReason": "toolUse" }, "then": { "exit": 2 }, "after": 1 }] }));
    let _p = Platform::set(true);
    settle_ms(700);
    let id = w.add("Stale during settle");
    let handles: Rc<RefCell<Vec<std::thread::JoinHandle<()>>>> = Rc::default();
    let h = hooked(&w, {
        let (id2, fake, stale, current, hs) = (id.clone(), w.peer.clone(), Rc::new(Cell::new(false)), Rc::new(Cell::new(false)), handles.clone());
        Box::new(move |op: &str, req: &Value, out: &TernRes<Value>| {
            if op == "agent.get" && !stale.get() {
                let gone = out.as_ref().map(|v| v.at("agent").is_null()).unwrap_or(false);
                let t = task(&id2);
                let pane = t.at("link").at("reviewer").t("pane");
                if !gone || t.s("stage") != "reviewing" || t.i("reviewRound") != 1 || !briefed(&fake, &pane) { return; }
                stale.set(true);
                let dir = tw_flow::flow::task::review_dir(&t);
                let v = stale_verdict(true, "Stale settle pass.");
                hs.borrow_mut().push(std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::write(dir.join("verdict.json"), v.to_string());
                }));
                return;
            }
            if op == "agent.start" && has_resume(req) && out.is_ok() && !current.get() {
                current.set(true);
                write_verdict(&id2, &json!({ "commit": "HEAD", "meets": true, "text": "Current pass.", "findings": [] }));
            }
        })
    });
    tw_flow::tern::cli::set_fake(Some(h));
    delegate(&id);
    let t = settle(&id);
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    for h in handles.borrow_mut().drain(..) { let _ = h.join(); }
    let head = t.t("reviewedHead");
    let hist = review_history(&t);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(read(&w.root.join("f.txt")), "1\n", "merged once after the current verdict");
    let resumes = resume_starts(&w);
    assert_eq!(reviewer_starts(&w), 2, "the first launch and one guarded resume");
    assert_eq!(resumes.len(), 1, "{resumes:?}");
    assert!(resumes[0].contains(&format!("--resume {}", t.t("reviewSession"))), "{resumes:?}");
    assert!(!resumes[0].contains("--session-id"), "{resumes:?}");
    assert_eq!(prompt_calls(&w), 2, "the brief is not typed again");
    assert_eq!((review_round(&t), t.i("reviewRounds")), (1, 0));
    assert!(!head.is_empty());
    assert_eq!(t.at("review").at("head"), &json!(head));
    assert_eq!((t.at("review").b("pass"), t.at("review").s("text")), (true, "Current pass."));
    assert_eq!(hist.len(), 1, "{hist:?}");
    assert!(hist.iter().all(|e| e.s("text") != "Stale settle pass."), "the stale verdict is never processed");
}

#[test]
fn a_stale_verdict_at_a_clean_exit_is_ignored_and_the_one_fresh_rereview_is_logged_once() {
    let w = world_with(Opts { repo: true, settings: json!({ SET: true, "merge.by": "itself" }), ..Default::default() });
    w.script(json!({
        "worker": [work(1)],
        "reviewer": [
            { "status": "working", "then": { "exit": true }, "after": 1 },
            { "verdict": { "meets": true, "text": "Fresh pass.", "findings": [] } }
        ]
    }));
    let _p = Platform::set(true);
    settle_ms(30);
    let id = w.add("Stale at clean exit");
    let h = hooked(&w, {
        let (id2, fake, fired) = (id.clone(), w.peer.clone(), Rc::new(Cell::new(false)));
        Box::new(move |op: &str, _req: &Value, out: &TernRes<Value>| {
            if op != "agent.get" || fired.get() { return; }
            let gone = out.as_ref().map(|v| v.at("agent").is_null()).unwrap_or(false);
            let t = task(&id2);
            let pane = t.at("link").at("reviewer").t("pane");
            if !gone || t.s("stage") != "reviewing" || t.i("reviewRound") != 1 || !briefed(&fake, &pane) { return; }
            fired.set(true);
            write_verdict(&id2, &stale_verdict(true, "Stale clean-exit pass."));
        })
    });
    tw_flow::tern::cli::set_fake(Some(h));
    delegate(&id);
    let t = settle(&id);
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    let hist = review_history(&t);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(read(&w.root.join("f.txt")), "1\n", "merged once after the fresh verdict");
    assert_eq!(reviewer_starts(&w), 2, "one more review, same round, no crash resume");
    assert!(resume_starts(&w).is_empty(), "no confirmed crash, no resume: {:?}", calls(&w));
    assert_eq!(prompt_calls(&w), 3, "the brief is typed again by the one fresh re-review");
    assert_eq!((review_round(&t), t.i("reviewRounds")), (1, 0));
    assert_eq!((t.at("review").b("pass"), t.at("review").s("text")), (true, "Fresh pass."));
    assert_eq!(hist.len(), 1, "the stale exit and the fresh re-review are one logged review: {hist:?}");
    assert!(hist.iter().all(|e| e.s("text") != "Stale clean-exit pass."), "the stale verdict is never processed");
}

#[test]
fn a_verdict_written_before_the_exit_is_merged_once_and_never_resumed() {
    let w = world_with(Opts { repo: true, settings: json!({ SET: true, "merge.by": "itself" }), ..Default::default() });
    w.script(json!({ "worker": [work(1)], "reviewer": [{ "status": "working", "ends": { "stopReason": "toolUse" }, "then": { "exit": 2 }, "after": 1 }] }));
    let _p = Platform::set(true);
    settle_ms(30);
    let id = w.add("Verdict before exit merges once");
    let h = hooked(&w, {
        let (id2, fake, fired) = (id.clone(), w.peer.clone(), Rc::new(Cell::new(false)));
        Box::new(move |op: &str, _req: &Value, out: &TernRes<Value>| {
            if op != "agent.get" || fired.get() { return; }
            let gone = out.as_ref().map(|v| v.at("agent").is_null()).unwrap_or(false);
            let t = task(&id2);
            let pane = t.at("link").at("reviewer").t("pane");
            if !gone || t.s("stage") != "reviewing" || t.i("reviewRound") != 1 || !briefed(&fake, &pane) { return; }
            fired.set(true);
            write_verdict(&id2, &json!({ "commit": "HEAD", "meets": true, "text": "Written before exit.", "findings": [] }));
        })
    });
    tw_flow::tern::cli::set_fake(Some(h));
    delegate(&id);
    let t = settle(&id);
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    let hist = review_history(&t);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(read(&w.root.join("f.txt")), "1\n", "the one written verdict merged the work once");
    assert_eq!(reviewer_starts(&w), 1, "the written verdict is used; no restart");
    assert!(resume_starts(&w).is_empty(), "{:?}", calls(&w));
    assert_eq!(prompt_calls(&w), 2, "the brief is not typed again");
    assert_eq!((review_round(&t), t.i("reviewRounds")), (1, 0));
    assert_eq!((t.at("review").b("pass"), t.at("review").s("text")), (true, "Written before exit."));
    assert_eq!(hist.len(), 1, "{hist:?}");
}

#[test]
fn a_clean_exit_after_the_one_resume_takes_the_old_fresh_rereview_once_and_logs_one_round() {
    let w = world_with(Opts { repo: true, settings: json!({ SET: true, "merge.by": "itself" }), ..Default::default() });
    w.script(json!({
        "worker": [work(1)],
        "reviewer": [
            { "status": "working", "ends": { "stopReason": "toolUse" }, "then": { "exit": 2 }, "after": 1 },
            { "verdict": { "meets": true, "text": "Fresh after the resumed exit.", "findings": [] } }
        ]
    }));
    let _p = Platform::set(true);
    settle_ms(30);
    let id = w.add("Resume then clean exit");
    let h = hooked(&w, {
        let (id2, fake, resumed, exited) = (id.clone(), w.peer.clone(), Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        Box::new(move |op: &str, req: &Value, out: &TernRes<Value>| {
            if op == "agent.start" && has_resume(req) && out.is_ok() { resumed.set(true); return; }
            if op != "agent.get" || !resumed.get() || exited.get() { return; }
            let t = task(&id2);
            let pane = t.at("link").at("reviewer").t("pane");
            if req.s("target") != pane || !out.as_ref().ok().is_some_and(|v| v.at("agent").is_object()) { return; }
            exited.set(true);
            let at = tw_flow::clock::now();
            let mut st = fake.st.borrow_mut();
            if let Some(p) = st["panes"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p.s("pane_id") == pane)) {
                p["agent"] = Value::Null;
                p["exited"] = json!({ "status": 0, "at": at });
            }
        })
    });
    tw_flow::tern::cli::set_fake(Some(h));
    delegate(&id);
    let t = settle(&id);
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    let hist = review_history(&t);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(read(&w.root.join("f.txt")), "1\n", "merged once after the fresh verdict");
    assert_eq!(reviewer_starts(&w), 3, "the first launch, one guarded resume, then the old one fresh re-review");
    assert_eq!(resume_starts(&w).len(), 1, "the resume is spent once: {:?}", calls(&w));
    assert_eq!(prompt_calls(&w), 3, "the brief is typed for the fresh re-review, never on the resume");
    assert_eq!((review_round(&t), t.i("reviewRounds")), (1, 0));
    assert_eq!((t.at("review").b("pass"), t.at("review").s("text")), (true, "Fresh after the resumed exit."));
    assert_eq!(hist.len(), 1, "the one fresh re-review is the review logged: {hist:?}");
}
