//! The Tern layer's transport: how a pane operation reaches Tern. One place, so the flow never starts a program for it.
//! Until the plugin channel is in (bootstrap plan, step 4), nothing answers: a call fails with `not_connected`, which the
//! flow reports as a failed step. Tests install a fake plugin peer on their thread (`set_fake`) that answers each
//! operation in turn, as the plugin will.
use crate::json::*;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// Why a pane operation failed: `not_connected` (no plugin answers yet), or what the peer said (`code`, `message`).
#[derive(Debug, Clone)]
pub struct TernError { pub code: String, pub message: String }
impl std::fmt::Display for TernError { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.message) } }
impl From<TernError> for crate::err::Error { fn from(e: TernError) -> Self { crate::err::Error::new(e.message) } }
pub type TernRes<T> = Result<T, TernError>;
pub fn err(code: &str, message: impl Into<String>) -> TernError { TernError { code: code.into(), message: message.into() } }
/// The error every operation gives while no plugin answers.
pub fn not_connected() -> TernError { err("not_connected", "Tern does not answer yet: the Tern plugin is not connected from this board") }

/// A stand-in for the Tern plugin, for tests: it answers each operation (its verb and its arguments) as the plugin will.
pub trait Peer {
    fn answer(&self, op: &str, args: &[String], input: &str) -> TernRes<Value>;
    /// The processes started by one process (its children), for the pane checks.
    fn kids(&self, _pid: i64) -> Vec<i64> { vec![] }
    fn alive(&self, _pid: i64) -> Option<bool> { None }
    fn wired_to(&self, pid: i64, group: &[i64]) -> Option<bool> { super::procs::real_wired_to(pid, group) }
    fn wiring(&self, pid: i64, group: &[i64]) -> super::procs::Wiring { use super::procs::Wiring as W; match self.wired_to(pid, group) { Some(true) => W::Agent, Some(false) => W::Elsewhere, None => W::Unknown } }
    fn command(&self, _pid: i64) -> Option<String> { None }
    fn kill(&self, _pid: i64) {}
}
thread_local! { static PEER: RefCell<Option<Rc<dyn Peer>>> = const { RefCell::new(None) }; }
/// Tests only: the plugin is this peer on this thread (None: no peer, as in production).
pub fn set_fake(f: Option<Rc<dyn Peer>>) { PEER.with(|x| *x.borrow_mut() = f); }
pub fn fake() -> Option<Rc<dyn Peer>> { PEER.with(|x| x.borrow().clone()) }

/// One operation: the peer's answer, or `not_connected`.
pub fn call(op: &str, args: &[String], input: &str) -> TernRes<Value> {
    match fake() { Some(p) => p.answer(op, args, input), None => Err(not_connected()) }
}
/// Whether the plugin can be reached from this process at all (a test's peer says so itself).
pub fn connected() -> bool { fake().is_some() }
/// The processes started by one process.
pub fn kids(pid: i64) -> Result<Vec<i64>, ()> {
    if let Some(f) = fake() { return Ok(f.kids(pid)); }
    crate::sys::children(pid)
}
pub fn args(a: &[&str]) -> Vec<String> { a.iter().map(|s| s.to_string()).collect() }
pub fn path_str(p: &Path) -> String { p.display().to_string() }
/// The session the board's operations are for: `TERN_WINGMAN_SESSION` when set, else the default one.
pub fn current_session() -> String { std::env::var("TERN_WINGMAN_SESSION").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "default".into()) }
/// Whether two session names are the same session.
pub fn same_session(a: &str, b: &str) -> bool { a == b }
/// Whether the plugin answers for the session the board is asked about: the one check that a session can be reached.
pub fn reachable() -> bool { connected() }
