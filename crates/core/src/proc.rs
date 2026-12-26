//! Runs a child process to its end, or kills it after a timeout: what it wrote, and how it ended. Host-neutral: the agents'
//! version and sign-in checks, the origin's git calls and the agents' own commands all wait this way.
use std::io::Read;
use std::time::{Duration, Instant};

/// What a finished child gave: its status, its output, its error output.
#[derive(Debug, Clone)]
pub struct Ran { pub status: i32, pub stdout: String, pub stderr: String }

/// Why a child could not be waited for: `timeout` (killed after the limit) or `spawn_failed`.
#[derive(Debug, Clone)]
pub struct ProcError { pub code: String, pub message: String }
impl std::fmt::Display for ProcError { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.message) } }
impl From<ProcError> for crate::err::Error { fn from(e: ProcError) -> Self { crate::err::Error::new(e.message) } }
pub type ProcRes<T> = Result<T, ProcError>;
fn perr(code: &str, message: impl Into<String>) -> ProcError { ProcError { code: code.into(), message: message.into() } }

/// Waits for a child, reading what it writes; kills it after `timeout_ms` (one too long to count: never).
pub fn wait_with_timeout(mut child: std::process::Child, timeout_ms: u64) -> ProcRes<Ran> {
    let mut out = child.stdout.take();
    let mut err = child.stderr.take();
    let t_out = std::thread::spawn(move || { let mut s = Vec::new(); if let Some(o) = out.as_mut() { let _ = o.read_to_end(&mut s); } s });
    let t_err = std::thread::spawn(move || { let mut s = Vec::new(); if let Some(o) = err.as_mut() { let _ = o.read_to_end(&mut s); } s });
    let until = Instant::now().checked_add(Duration::from_millis(timeout_ms));
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code().unwrap_or(-1),
            Ok(None) if until.is_some_and(|u| Instant::now() >= u) => { kill_tree(&mut child); return Err(perr("timeout", "the command did not answer in time")); }
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => return Err(perr("spawn_failed", e.to_string())),
        }
    };
    let stdout = String::from_utf8_lossy(&t_out.join().unwrap_or_default()).into_owned();
    let stderr = String::from_utf8_lossy(&t_err.join().unwrap_or_default()).into_owned();
    Ok(Ran { status, stdout, stderr })
}
/// Kills a child that ran past its limit, with what it started. On Windows `git` is a launcher that runs the real program
/// as its child, so killing the launcher alone leaves that child running: a timed-out push went on and landed. `taskkill
/// /T` ends the whole tree first; the kill of the child itself is the fallback and the wait reaps it.
fn kill_tree(child: &mut std::process::Child) {
    #[cfg(windows)]
    { let _ = std::process::Command::new("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status(); }
    let _ = child.kill();
    let _ = child.wait();
}
