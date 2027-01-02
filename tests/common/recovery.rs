//! Shared scaffolding for crash recovery, reviewer recovery and launch-guard tests: verified-platform stand-in,
//! crash world, crash timing and Tern hooks.
use super::{calls, delegate, git, on_pane, pane_exit, peer, settle, starts, task, world_with, Opts, World};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tw_flow::json::*;
use tw_flow::tern::cli::{Peer, TernRes};
use tw_flow::tern::Tern;

/// Stands in a verified or unverified platform on this test's thread and clears it on drop (None: the real platform).
pub struct Platform;
impl Platform {
    pub fn set(on: bool) -> Self { tw_flow::hook::crash::set_platform_verified(Some(on)); Platform }
}
impl Drop for Platform { fn drop(&mut self) { tw_flow::hook::crash::set_platform_verified(None); } }
pub fn settle_ms(ms: i64) { unsafe { std::env::set_var("TERN_WINGMAN_CRASH_SETTLE_MS", ms.to_string()) } }
pub fn api(w: &World) -> Tern { Tern::new(Some(w.socket.clone())) }
pub fn reconcile_now(w: &World, id: &str) { tw_flow::hook::reconcile(&task(id), &api(w)); }
pub fn worker_starts(w: &World) -> usize { starts(w).len() }
pub fn reviewer_starts(w: &World) -> usize { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).count() }
pub fn prompt_calls(w: &World) -> usize { calls(w).iter().filter(|c| c.starts_with("agent prompt ")).count() }
pub fn resume_starts(w: &World) -> Vec<String> { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c) && c.contains("--resume")).cloned().collect() }
pub fn has_resume(req: &Value) -> bool { req.at("args").as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some("--resume"))) }

/// A worker world with crash recovery on or off and its first turn open on an interrupted tool call.
pub fn crash_world(on: bool) -> World {
    let settings = if on { json!({ "worker.crashRecovery": true }) } else { json!({}) };
    let w = world_with(Opts { repo: true, settings, ..Default::default() });
    w.script(json!({ "worker": [{ "ends": { "stopReason": "toolUse" }, "status": "working" }] }));
    w
}
/// A task delegated and settled into a working stage: its id and pane.
pub fn working(w: &World, title: &str) -> (String, String) {
    let id = w.add(title);
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    (id, t.at("link").t("pane"))
}
pub fn crash_at(w: &World, pane: &str, status: i64) {
    tw_flow::clock::set(Some(tw_flow::clock::now()));
    pane_exit(w, pane, status);
    on_pane(w, pane);
}
pub fn after_settle(w: &World, id: &str) {
    tw_flow::clock::advance(6_000);
    reconcile_now(w, id);
}
pub fn transcript_of(id: &str) -> std::path::PathBuf {
    let t = task(id);
    tw_flow::agents::adapter::transcript("omp", &t.t("session"), &tw_flow::store::repos::cwd_of(&t)).expect("the session file exists")
}
pub fn append(file: &std::path::Path, v: Value) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().append(true).open(file).unwrap();
    writeln!(f, "{v}").unwrap();
}
/// Writes a verdict as a reviewer does, naming the worktree's current head unless the verdict names a commit itself.
pub fn write_verdict(id: &str, v: &Value) {
    let t = task(id);
    let head = git(std::path::Path::new(&t.s("worktree")), &["rev-parse", "HEAD"]);
    let mut v = v.clone();
    if v.at("commit").is_null() || v.s("commit").is_empty() || v.s("commit") == "HEAD" { v["commit"] = json!(head); }
    let dir = tw_flow::flow::task::review_dir(&t);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("verdict.json"), v.to_string()).unwrap();
}
pub fn briefed(fake: &Rc<peer::FakePeer>, pane: &str) -> bool { fake.st.borrow().arr("calls").iter().any(|c| text(c).starts_with(&format!("agent prompt {pane} "))) }

/// The fake Tern peer with optional hooks before and after each answer, so a test can act while a review runs.
pub struct Hooked {
    pub inner: Rc<peer::FakePeer>,
    pub before: RefCell<Option<Box<dyn FnMut(&str, &Value)>>>,
    pub after: RefCell<Option<Box<dyn FnMut(&str, &Value, &TernRes<Value>)>>>,
    pub busy: Cell<bool>,
}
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
    fn kill(&self, pid: i64) { self.inner.kill(pid); }
}
pub fn hooked(w: &World, after: Box<dyn FnMut(&str, &Value, &TernRes<Value>)>) -> Rc<Hooked> {
    Rc::new(Hooked { inner: w.peer.clone(), before: RefCell::new(None), after: RefCell::new(Some(after)), busy: Cell::new(false) })
}
