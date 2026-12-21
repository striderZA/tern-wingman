//! One end of the wire to the plugin: requests that wait for their answer. `request` writes a `req` line and blocks the
//! calling thread until the reader hands over the plugin's `res` with the same id, the time is up, or the wire is gone.
//! Many threads (the loop's jobs, the keeper's tick, the relay for detached runners) may ask at once: each waits on its
//! own channel.
use super::cli::{err, TernRes};
use super::wire::req_line;
use crate::json::*;
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

pub struct Link {
    out: Mutex<Box<dyn Write + Send>>,
    next: AtomicU64,
    waiting: Mutex<HashMap<u64, Sender<TernRes<Value>>>>,
    open: AtomicBool,
}
/// How long a request waits for the plugin when it names no time: a host call has a 2 s budget on Tern's side.
pub const WAIT_MS: u64 = 5000;

impl Link {
    pub fn new(out: Box<dyn Write + Send>) -> Link { Link { out: Mutex::new(out), next: AtomicU64::new(1), waiting: Mutex::new(HashMap::new()), open: AtomicBool::new(true) } }
    pub fn is_open(&self) -> bool { self.open.load(Ordering::SeqCst) }
    /// A line of the wire written whole (lines of two threads never mix).
    pub fn send_line(&self, line: &str) -> TernRes<()> {
        if !self.is_open() { return Err(err("disconnected", "the Tern plugin is gone")); }
        let mut out = self.out.lock().unwrap();
        writeln!(out, "{line}").and_then(|_| out.flush()).map_err(|e| { self.open.store(false, Ordering::SeqCst); err("disconnected", format!("the Tern plugin cannot be written to: {e}")) })
    }
    pub fn request(&self, op: &str, params: &Value) -> TernRes<Value> { self.request_for(op, params, WAIT_MS) }
    pub fn request_for(&self, op: &str, params: &Value, wait_ms: u64) -> TernRes<Value> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = channel();
        self.waiting.lock().unwrap().insert(id, tx);
        if let Err(e) = self.send_line(&req_line(id, op, params)) { self.waiting.lock().unwrap().remove(&id); return Err(e); }
        match rx.recv_timeout(Duration::from_millis(wait_ms)) {
            Ok(r) => r,
            Err(_) => { self.waiting.lock().unwrap().remove(&id); Err(err("timeout", format!("the Tern plugin did not answer {op} in {wait_ms} ms"))) }
        }
    }
    /// The plugin's answer to request `id`. An id nobody waits for (it timed out, or was never asked) is dropped.
    pub fn resolve(&self, id: u64, result: TernRes<Value>) -> bool {
        match self.waiting.lock().unwrap().remove(&id) { Some(tx) => tx.send(result).is_ok(), None => false }
    }
    /// The wire ended: every request still waiting fails now, and none is taken after.
    pub fn close(&self, why: &str) {
        self.open.store(false, Ordering::SeqCst);
        for (_, tx) in self.waiting.lock().unwrap().drain() { let _ = tx.send(Err(err("disconnected", why))); }
    }
}
