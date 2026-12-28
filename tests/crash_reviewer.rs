//! Reviewer exits with verdict protection (WNG-64 P3): before deciding to restart, the current review attempt's
//! verdict file is reconciled. A verdict already written, or arriving within the settle window, is processed once
//! without rerunning the review. Only a confirmed omp crash before the verdict allows one guarded resume of the same
//! reviewer session (same round, same target, brief not re-typed); a second crash fails with the existing review error.
//! A resumed reviewer that sits idle at its prompt is continued once by the cut-off path, as a worker is.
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
fn work() -> Value { json!({ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }) }
fn reviewer_starts(w: &World) -> usize { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).count() }
fn prompt_calls(w: &World) -> usize { calls(w).iter().filter(|c| c.starts_with("agent prompt ")).count() }
fn resume_starts(w: &World) -> Vec<String> { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c) && c.contains("--resume")).cloned().collect() }
fn reviewer_world(script: Value, settings: Value) -> World {
    let w = world_with(Opts { repo: true, settings, ..Default::default() });
    w.script(json!({ "worker": [work()], "reviewer": script }));
    w
}
fn verdict(meets: bool, text: &str, findings: Value) -> Value { json!({ "meets": meets, "text": text, "findings": findings }) }
fn write_verdict(id: &str, v: &Value) {
    let t = task(id);
    let head = git(std::path::Path::new(&t.s("worktree")), &["rev-parse", "HEAD"]);
    let mut v = v.clone();
    v["commit"] = json!(head);
    let dir = tw_flow::flow::task::review_dir(&t);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("verdict.json"), v.to_string()).unwrap();
}
fn has_resume(req: &Value) -> bool { req.at("args").as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some("--resume"))) }

/// The fake Tern peer with a look before and after each answer, so a test can act while a review runs.
struct Hooked { inner: Rc<peer::FakePeer>, before: RefCell<Option<Box<dyn FnMut(&str, &Value)>>>, after: RefCell<Option<Box<dyn FnMut(&str, &Value, &TernRes<Value>)>>>, busy: Cell<bool> }
impl Peer for Hooked {
    fn answer(&self, op: &str, args: &[String], input: &str) -> TernRes<Value> {
        let req: Value = serde_json::from_str(input).unwrap_or(json!({}));
        if !self.busy.get() {
            self.busy.set(true);
            if let Some(f) = self.before.borrow_mut().as_mut() { f(op, &req); }
            self.busy.set(false);
        }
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
    fn kill(&self, pid: i64) { self.inner.kill(pid) }
}

#[test]
fn a_reviewer_that_exited_after_writing_its_verdict_is_not_rerun() {
    // The verdict is written in the gap after the loop has seen the reviewer gone and before it decides to restart:
    // the top-of-loop check cannot see it, so only the exit reconciliation keeps the review from being rerun.
    let w = reviewer_world(json!([
        { "status": "working", "ends": { "stopReason": "toolUse" }, "then": { "exit": 2 }, "after": 1 },
        { "verdict": { "meets": true, "findings": [], "text": "Looks right." } }
    ]), json!({ SET: true }));
    let _p = Platform::set(true);
    settle_ms(30);
    let id = w.add("Verdict then exit");
    let h = Rc::new(Hooked { inner: w.peer.clone(), before: RefCell::new(None), after: RefCell::new(None), busy: Cell::new(false) });
    {
        let (id2, fake, fired) = (id.clone(), w.peer.clone(), Cell::new(false));
        *h.after.borrow_mut() = Some(Box::new(move |op: &str, _req: &Value, out: &TernRes<Value>| {
            if op != "agent.get" || fired.get() { return; }
            let gone = out.as_ref().map(|v| v.at("agent").is_null()).unwrap_or(false);
            let t = task(&id2);
            let pane = t.at("link").at("reviewer").t("pane");
            let briefed = fake.st.borrow().arr("calls").iter().any(|c| text(c).starts_with(&format!("agent prompt {pane} ")));
            if !gone || !briefed || t.s("stage") != "reviewing" { return; }
            fired.set(true);
            write_verdict(&id2, &verdict(true, "Looks right.", json!([])));
        }));
    }
    tw_flow::tern::cli::set_fake(Some(h));
    delegate(&id);
    let t = settle(&id);
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    let head = git(std::path::Path::new(&t.s("worktree")), &["rev-parse", "HEAD"]);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(reviewer_starts(&w), 1, "the written verdict is used; no restart");
    assert!(resume_starts(&w).is_empty());
    assert_eq!(prompt_calls(&w), 2, "the brief is not typed again");
    assert_eq!((review_round(&t), t.t("reviewedHead")), (1, head.clone()));
    assert_eq!(t.at("review").at("head"), &json!(head));
    assert_eq!((t.at("review").b("pass"), t.at("review").s("gate")), (true, "major"));
    assert_eq!(review_history(&t).len(), 1);
}

#[test]
fn a_verdict_arriving_within_the_settle_window_is_processed_once_without_rerunning_the_review() {
    // Even with crash recovery on, the arriving verdict is reconciled before any decision to resume.
    let w = reviewer_world(json!([{ "status": "working", "then": { "exit": 2 }, "after": 1 }]), json!({ SET: true }));
    let _p = Platform::set(true);
    settle_ms(1500);
    let id = w.add("Verdict during settle");
    let h = Rc::new(Hooked { inner: w.peer.clone(), before: RefCell::new(None), after: RefCell::new(None), busy: Cell::new(false) });
    let handles: Rc<RefCell<Vec<std::thread::JoinHandle<()>>>> = Rc::default();
    {
        let (id2, fake, fired, hs) = (id.clone(), w.peer.clone(), Rc::new(Cell::new(false)), handles.clone());
        *h.after.borrow_mut() = Some(Box::new(move |op: &str, _req: &Value, out: &TernRes<Value>| {
            if op != "agent.get" || fired.get() { return; }
            let gone = out.as_ref().map(|v| v.at("agent").is_null()).unwrap_or(false);
            let t = task(&id2);
            let pane = t.at("link").at("reviewer").t("pane");
            let briefed = fake.st.borrow().arr("calls").iter().any(|c| text(c).starts_with(&format!("agent prompt {pane} ")));
            if !gone || !briefed || t.s("stage") != "reviewing" { return; }
            fired.set(true);
            let head = git(std::path::Path::new(&t.s("worktree")), &["rev-parse", "HEAD"]);
            let dir = tw_flow::flow::task::review_dir(&t);
            let mut v = verdict(true, "Looks right.", json!([]));
            v["commit"] = json!(head);
            hs.borrow_mut().push(std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(120));
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(dir.join("verdict.json"), v.to_string());
            }));
        }));
    }
    tw_flow::tern::cli::set_fake(Some(h));
    delegate(&id);
    let t = settle(&id);
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    for h in handles.borrow_mut().drain(..) { let _ = h.join(); }
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(reviewer_starts(&w), 1, "the arrived verdict is processed once; no restart");
    assert_eq!((review_round(&t), t.at("review").b("pass")), (1, true));
}

#[test]
fn a_confirmed_crash_before_the_verdict_resumes_the_same_reviewer_session_once() {
    let w = reviewer_world(json!([{ "status": "working", "ends": { "stopReason": "toolUse" }, "then": { "exit": 2 }, "after": 1 }]), json!({ SET: true }));
    let _p = Platform::set(true);
    settle_ms(30);
    let id = w.add("Crash then resume");
    let h = Rc::new(Hooked { inner: w.peer.clone(), before: RefCell::new(None), after: RefCell::new(None), busy: Cell::new(false) });
    {
        let (id2, wrote) = (id.clone(), Rc::new(Cell::new(false)));
        *h.after.borrow_mut() = Some(Box::new(move |op: &str, req: &Value, out: &TernRes<Value>| {
            if op != "agent.start" || !has_resume(req) || out.is_err() || wrote.replace(true) { return; }
            write_verdict(&id2, &verdict(true, "One small thing.", json!([{ "severity": "minor", "subject": "A name", "where": "f.txt", "proof": "read it" }])));
        }));
    }
    tw_flow::tern::cli::set_fake(Some(h));
    delegate(&id);
    let t = settle(&id);
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    let head = git(std::path::Path::new(&t.s("worktree")), &["rev-parse", "HEAD"]);
    let session = t.t("reviewSession");
    let resumes = resume_starts(&w);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(reviewer_starts(&w), 2, "the first launch and one guarded resume");
    assert_eq!(resumes.len(), 1, "{resumes:?}");
    assert!(resumes[0].contains(&format!("--resume {session}")), "{resumes:?}");
    assert!(!resumes[0].contains("--session-id"), "{resumes:?}");
    assert_eq!(prompt_calls(&w), 2, "the worker's prompt and the one brief; the brief is not typed again");
    assert_eq!((review_round(&t), t.t("reviewedHead")), (1, head.clone()));
    assert_eq!(t.at("review").at("head"), &json!(head));
    assert_eq!((t.at("review").b("pass"), t.at("review").s("gate")), (true, "major"), "gate semantics preserved: minor does not block");
    assert_eq!(t.at("review").arr("findings").len(), 1);
    assert_eq!(review_history(&t).len(), 1);
}

#[test]
fn a_second_crash_after_the_one_resume_fails_with_the_existing_review_error() {
    let w = reviewer_world(json!([{ "status": "working", "ends": { "stopReason": "toolUse" }, "then": { "exit": 2 }, "after": 1 }]), json!({ SET: true }));
    let _p = Platform::set(true);
    settle_ms(30);
    let id = w.add("Crash twice");
    let h = Rc::new(Hooked { inner: w.peer.clone(), before: RefCell::new(None), after: RefCell::new(None), busy: Cell::new(false) });
    {
        let (id2, fake, resumed, crashed) = (id.clone(), w.peer.clone(), Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        *h.before.borrow_mut() = Some(Box::new(move |op: &str, req: &Value| {
            if op == "agent.start" && has_resume(req) { resumed.set(true); return; }
            if op != "agent.get" || !resumed.get() || crashed.get() { return; }
            let pane = task(&id2).at("link").at("reviewer").t("pane");
            if req.s("target") != pane { return; }
            let idx = { let st = fake.st.borrow(); st.arr("panes").iter().position(|p| p.s("pane_id") == pane && p.at("agent").is_object()) };
            if let Some(i) = idx {
                let mut st = fake.st.borrow_mut();
                st["panes"][i]["agent"] = Value::Null;
                st["panes"][i]["exited"] = json!({ "status": 1, "at": tw_flow::clock::now() });
                crashed.set(true);
            }
        }));
    }
    tw_flow::tern::cli::set_fake(Some(h));
    delegate(&id);
    let t = settle(&id);
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    assert_eq!(reviewer_starts(&w), 2, "the first launch and one resume, then failed");
    assert_eq!(resume_starts(&w).len(), 1);
    assert_eq!(prompt_calls(&w), 2);
    assert!(t.at("failure").s("detail").contains("the reviewer exited without a verdict"), "{}", t.at("failure"));
    assert_eq!(review_round(&t), 1);
    assert_eq!(review_history(&t).len(), 1);
    assert!(review_history(&t)[0].t("error").contains("the reviewer exited without a verdict"), "{:?}", review_history(&t));
}

#[test]
fn a_resumed_reviewer_cut_off_with_a_tool_in_flight_is_left_for_manual_resume() {
    // WNG-65 P4: a cut-off turn whose tool may have run is not continued automatically. The reviewer is marked
    // visibly waiting for manual resume; a stale Tern "working" does not undo that, and a human message in its pane
    // clears the marker and lets the review complete.
    let w = reviewer_world(json!([
        { "status": "working", "ends": { "stopReason": "toolUse" }, "then": { "exit": 2 }, "after": 1 }
    ]), json!({ SET: true, "review.timeout": "10s" }));
    let _p = Platform::set(true);
    settle_ms(30);
    let id = w.add("Reviewer tool in flight");
    let (marked, waiting, early, held, resumed) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)), Rc::new(Cell::new(false)), Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
    let h = Rc::new(Hooked { inner: w.peer.clone(), before: RefCell::new(None), after: RefCell::new(None), busy: Cell::new(false) });
    {
        let (id2, fake, hydrated, fired, marked, waiting, early, held, resumed) = (id.clone(), w.peer.clone(), Rc::new(Cell::new(false)), Rc::new(Cell::new(false)), marked.clone(), waiting.clone(), early.clone(), held.clone(), resumed.clone());
        let polls = Rc::new(Cell::new(0usize));
        let human_sent = Rc::new(Cell::new(false));
        *h.after.borrow_mut() = Some(Box::new(move |op: &str, req: &Value, out: &TernRes<Value>| {
            if op == "agent.start" && has_resume(req) && out.is_ok() && !hydrated.replace(true) {
                let t = task(&id2);
                let (pane, cwd, session) = (t.at("link").at("reviewer").t("pane"), std::path::PathBuf::from(t.s("worktree")), t.t("reviewSession"));
                if let Some(turn) = tw_flow::agents::installed::read_turn_of("omp", None, &session, &cwd, false) {
                    if let Some(f) = turn.file { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(f) { let _ = writeln!(f, "{{\"type\":\"custom\",\"customType\":\"session_activation\"}}"); } }
                }
                let brief = { let st = fake.st.borrow(); st.arr("calls").iter().find_map(|c| text(c).strip_prefix(&format!("agent prompt {pane} ")).map(String::from)) };
                let pos = { let st = fake.st.borrow(); st["panes"].as_array().and_then(|a| a.iter().position(|p| p.s("pane_id") == pane)) };
                if let (Some(brief), Some(p)) = (brief, pos) { fake.st.borrow_mut()["panes"][p]["agent"]["prompts"] = json!([brief]); }
                return;
            }
            let t = task(&id2);
            let pane = t.at("link").at("reviewer").t("pane");
            if op != "agent.get" || !hydrated.get() || req.s("target") != pane || !out.as_ref().ok().is_some_and(|v| v.at("agent").is_object()) { return; }
            let briefed = fake.st.borrow().arr("calls").iter().any(|c| text(c).starts_with(&format!("agent prompt {pane} ")));
            if !briefed { return; }
            if !fired.replace(true) {
                let (row, now) = (task(&id2), tw_flow::clock::now());
                tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&row), now);
                tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&row), now + 21_000);
                let t = task(&id2);
                marked.set(t.i("reviewCutoffManual") > 0 && t.s("msg").contains("tool call") && t.s("msg").contains("manually"));
                // Tern still reports the restored pane as working, as it can after a daemon restore.
                let mut st = fake.st.borrow_mut();
                if let Some(p) = st["panes"].as_array().and_then(|a| a.iter().position(|p| p.s("pane_id") == pane)) {
                    let seq = st.i("seq") + 1; st["seq"] = json!(seq);
                    st["panes"][p]["agent"]["status"] = json!("working"); st["panes"][p]["agent"]["seq"] = json!(seq); st["panes"][p]["agent"]["completion"] = Value::Null;
                }
                return;
            }
            if t.s("stage") == "reviewneeds" && t.i("reviewCutoffManual") > 0 {
                let pane_open = fake.st.borrow().arr("panes").iter().any(|p| p.s("pane_id") == pane);
                waiting.set(pane_open && t.t("msg").contains("tool call") && t.t("msg").contains("manually"));
            }
            let sent = human_sent.get();
            if !sent && t.s("stage") == "reviewneeds" && t.i("reviewCutoffManual") > 0 { held.set(true); }
            if !sent && t.s("stage") == "reviewing" && t.i("reviewCutoffManual") == 0 { early.set(true); }
            let n = polls.get() + 1; polls.set(n);
            if !sent && n == 4 {
                // A human message in the reviewer's pane: the restart activation is followed by a user message.
                let session = t.t("reviewSession");
                let folder = std::path::PathBuf::from(t.s("worktree"));
                if let Some(f) = tw_flow::agents::adapter::transcript("omp", &session, &folder) {
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(f) {
                        let _ = writeln!(f, "{}", json!({ "type": "message", "id": "human1", "message": { "role": "user", "content": [{ "type": "text", "text": "Continue your review." }] } }));
                    }
                }
                human_sent.set(true);
                return;
            }
            if sent {
                if t.s("stage") == "reviewing" && t.i("reviewCutoffManual") == 0 {
                    resumed.set(true);
                    let v = verdict(true, "Manual review resumed.", json!([]));
                    write_verdict(&id2, &v);
                } else if n >= 12 {
                    let v = verdict(true, "Manual review resumed.", json!([]));
                    write_verdict(&id2, &v);
                }
            }
        }));
    }
    tw_flow::tern::cli::set_fake(Some(h));
    delegate(&id);
    let t = settle(&id);
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    assert!(marked.get(), "the reviewer was marked for manual resume");
    assert!(waiting.get(), "the review runner put it in reviewneeds with the reviewer pane still open");
    assert!(!early.get(), "a stale Tern working status must not clear the manual marker before a human message");
    assert!(held.get(), "the task stayed reviewneeds/manual while Tern reported working and no human wrote");
    assert!(resumed.get(), "a human message after the activation resumed the review");
    assert_eq!((reviewer_starts(&w), resume_starts(&w).len(), prompt_calls(&w)), (2, 1, 2), "first launch, one resume, no automatic continuation");
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!((t.at("review").s("text"), review_round(&t), review_history(&t).len()), ("Manual review resumed.", 1, 1));
    assert_eq!(t.i("reviewCutoffManual"), 0, "the manual marker clears once the review completes");
}

#[test]
fn a_stale_manual_cutoff_marker_is_cleared_when_a_new_review_starts() {
    // A marker can be left behind by an aborted review or a verdict that landed before the loop moved the task to
    // reviewneeds. A later review or retry must start normally and must not be skipped by cut_off's marker guard.
    let w = reviewer_world(json!([
        { "verdict": { "meets": true, "text": "Fresh review.", "findings": [] } }
    ]), json!({}));
    let id = w.add("Stale manual marker");
    delegate(&id);
    tw_flow::store::tasks::patch(&id, |t| { t.put("reviewCutoffManual", tw_flow::clock::now()); }).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(t.i("reviewCutoffManual"), 0, "the new review clears a stale manual cutoff marker");
    assert_eq!(t.at("review").s("text"), "Fresh review.");
}

#[test]
fn a_reviewer_that_exits_before_a_verdict_without_crash_evidence_is_rereviewed_once_then_fails() {
    let dies = json!({ "status": "working", "then": { "exit": true }, "after": 2 });
    let w = reviewer_world(json!([dies.clone(), dies]), json!({ SET: true }));
    settle_ms(20);
    let id = w.add("Exit before verdict");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    assert_eq!(reviewer_starts(&w), 2, "one more review by itself, then failed");
    assert!(t.at("failure").s("detail").contains("the reviewer exited without a verdict"), "{}", t.at("failure"));
}

#[test]
fn a_crash_shaped_exit_without_the_gate_keeps_the_old_rereview_path_and_never_resumes() {
    let crash = json!({ "status": "working", "ends": { "stopReason": "toolUse" }, "then": { "exit": 2 }, "after": 1 });
    let pass = json!({ "verdict": { "meets": true, "findings": [], "text": "Looks right." } });
    // Setting off, then setting on but an unverified platform: neither may resume the reviewer.
    for (settings, platform) in [(json!({}), true), (json!({ SET: true }), false)] {
        let _p = Platform::set(platform);
        let w = reviewer_world(json!([crash.clone(), pass.clone()]), settings);
        settle_ms(30);
        let id = w.add("No gate");
        delegate(&id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
        assert_eq!(reviewer_starts(&w), 2, "old re-review path, once");
        assert!(resume_starts(&w).is_empty(), "no guarded resume without the gate: {:?}", calls(&w));
        assert_eq!(review_round(&t), 1);
        assert_eq!(prompt_calls(&w), 3, "the brief is typed again by the fresh re-review");
    }
}

#[test]
fn a_resumed_reviewer_idle_at_its_prompt_is_continued_once_and_logs_one_verdict() {
    // omp --resume reopens the session at its prompt and does not go on with the cut-off turn (live WNG-77). The board's
    // cut-off continuation must continue the reviewer's own turn once, as a worker's, without a second launch or brief.
    // The live reviewer took the brief and was killed before any assistant/tool entry (the WNG-77 transcript ended in
    // `user` then `session_activation`), so this is the safe unfinished turn.
    let w = reviewer_world(json!([
        { "status": "working", "then": { "exit": 2 }, "after": 1 },
        { "verdict": { "meets": true, "text": "Continued review pass.", "findings": [] } }
    ]), json!({ SET: true, "merge.by": "itself", "review.timeout": "5s" }));
    let _p = Platform::set(true);
    settle_ms(30);
    w.patch(|s| s["saves"] = json!(true)); // the reviewer saved the brief it took, with no assistant entry yet
    let id = w.add("Resume then continue");
    let h = Rc::new(Hooked { inner: w.peer.clone(), before: RefCell::new(None), after: RefCell::new(None), busy: Cell::new(false) });
    {
        let (id2, fake, hydrated, fired) = (id.clone(), w.peer.clone(), Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
        *h.after.borrow_mut() = Some(Box::new(move |op: &str, req: &Value, out: &TernRes<Value>| {
            if op == "agent.start" && has_resume(req) && out.is_ok() && !hydrated.replace(true) {
                let t = task(&id2);
                let (pane, cwd, session) = (t.at("link").at("reviewer").t("pane"), std::path::PathBuf::from(t.s("worktree")), t.t("reviewSession"));
                if let Some(turn) = tw_flow::agents::installed::read_turn_of("omp", None, &session, &cwd, false) {
                    if let Some(f) = turn.file { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(f) { let _ = writeln!(f, "{{\"type\":\"custom\",\"customType\":\"session_activation\"}}"); } }
                }
                // A resumed omp already has the brief in its session: give the fake agent that same conversation history.
                let brief = { let st = fake.st.borrow(); st.arr("calls").iter().find_map(|c| text(c).strip_prefix(&format!("agent prompt {pane} ")).map(String::from)) };
                let pos = { let st = fake.st.borrow(); st["panes"].as_array().and_then(|a| a.iter().position(|p| p.s("pane_id") == pane)) };
                if let (Some(brief), Some(p)) = (brief, pos) { fake.st.borrow_mut()["panes"][p]["agent"]["prompts"] = json!([brief]); }
                return;
            }
            let t = task(&id2);
            let pane = t.at("link").at("reviewer").t("pane");
            if op != "agent.get" || !hydrated.get() || fired.get() || req.s("target") != pane || !out.as_ref().ok().is_some_and(|v| v.at("agent").is_object()) { return; }
            let briefed = fake.st.borrow().arr("calls").iter().any(|c| text(c).starts_with(&format!("agent prompt {pane} ")));
            if !briefed { return; }
            fired.set(true);
            let (row, now) = (task(&id2), tw_flow::clock::now());
            tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&row), now);
            tw_flow::finish::cut_off::continue_cut_off(std::slice::from_ref(&row), now + 21_000);
        }));
    }
    tw_flow::tern::cli::set_fake(Some(h));
    delegate(&id);
    let t = settle(&id);
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    let hist = review_history(&t);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(read(&w.root.join("f.txt")), "v1\n", "merged once");
    assert_eq!((reviewer_starts(&w), resume_starts(&w).len(), prompt_calls(&w)), (2, 1, 3), "first launch, one resume, one cut-off continuation");
    assert_eq!((t.at("review").s("text"), review_round(&t), t.i("reviewRounds")), ("Continued review pass.", 1, 0));
    assert_eq!(hist.len(), 1, "{hist:?}");
}
