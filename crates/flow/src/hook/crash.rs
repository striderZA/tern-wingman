//! Automatic recovery of an omp worker whose program crashed mid-turn. Off unless `worker.crashRecovery` is on and
//! the platform is one where omp's exit behavior was measured (Windows, WNG-65). Only evidence that agrees is a
//! crash: Tern reachable and still listing the pane, the task working with no live runner, a nonzero pane exit
//! recorded with its time, the settle window elapsed, no pane close, no explicit stop, and a readable conversation
//! that ends in an unfinished turn with no normal or signal exit marker. Everything else stays manual. The restart
//! resumes the same session in the same pane and worktree without sending a prompt, once; a second exit fails the
//! task. It never re-arms the task or resets its counters or limits. The launch is bounded (`delegate::ready`): the
//! intended session must report ready within the timeout, a no-start retries at most once in a fresh tab after
//! confirming there is no live replacement, and a pane still holding another program is reported, never typed into.
use crate::agents::installed::read_turn_of;
use crate::clock::{iso, now};
use crate::delegate::{resumable, start_agent};
use crate::flow;
use crate::json::*;
use crate::runner::{claim, is_aborted, release, runner_alive, spawn_claimed, Guard};
use crate::store::failures::failure_patch;
use crate::store::inbox::pending_text;
use crate::store::repos::cwd_of;
use crate::store::settings::lookup::setting;
use crate::store::tasks::{update_wait, Change, Task};
use crate::tern::Tern;
use std::cell::Cell;
use std::path::Path;

/// The setting that allows automatic recovery. Off by default.
pub const SETTING: &str = "worker.crashRecovery";
/// How long after a pane exit the board waits before classifying it: the observed action-to-close maximum on Windows
/// was 1.14 s (WNG-65); 5 s is the conservative gate of WNG-64 revision 3.
pub const SETTLE_MS: i64 = 5000;
/// The runner job that resumes a crashed worker.
pub const JOB: &str = "crash";

/// The omp exit status and when the pane recorded it.
pub struct Exit { pub status: i64, pub at: i64 }

thread_local! { static VERIFIED: Cell<Option<bool>> = const { Cell::new(None) }; }
/// Tests only: stand in a verified or unverified platform on this thread (None: the real one).
pub fn set_platform_verified(v: Option<bool>) { VERIFIED.with(|c| c.set(v)); }
fn platform_verified() -> bool { VERIFIED.with(|c| c.get()).unwrap_or(cfg!(windows)) }
/// Recovery is enabled only where omp's exit behavior was measured (Windows), and only when the setting says so.
pub fn enabled(t: &Task) -> bool { platform_verified() && setting(SETTING, Some(t)) == json!(true) }

/// The pane exit the gate may classify as a crash, or None when any piece of evidence is missing or disagrees.
pub fn crash_evidence(t: &Task, api: &Tern) -> Option<Exit> {
    if !enabled(t) || t.b("archivedAt") || t.s("stage") != "working" || t.s("agent") != "omp" { return None; }
    // No explicit stop: a stop sets the stage to `stopped`; a working task carries no stop since it was armed.
    if t.i("stoppedAt") > 0 && t.i("stoppedAt") >= t.i("armedAt") { return None; }
    let pane_id = t.at("link").t("pane");
    if pane_id.is_empty() { return None; }
    let pane = api.pane_get(&pane_id)?;
    let exited = pane.at("exited");
    let status = exited.at("status").as_i64()?;
    let at = exited.at("at").as_i64()?;
    if status == 0 { return None; } // a clean exit is never a crash
    // The exit belongs to the turn that is open now, not one a reply has since re-armed; text waiting for the agent
    // (a reply after an exit) is the restart job's to deliver, never a crash restart's to drop.
    if at < t.i("armedAt") || t.b("sent") || t.b("unsent") || !pending_text(&t.s("id")).is_empty() { return None; }
    if now() - at < SETTLE_MS { return None; } // a close can still follow: wait it out
    if !api.alive() { return None; } // Tern must answer
    if api.pane_listed(&pane_id) != Some(true) { return None; } // the pane is still listed, not closed
    if !matches!(api.agent_get(&pane_id), Ok(None)) { return None; } // no live agent is started over
    let session = t.t("session");
    if session.is_empty() || !resumable(t) { return None; } // the same conversation must be reopenable
    let turn = read_turn_of("omp", t.so("transcript").map(Path::new), &session, &cwd_of(t), false)?;
    if !turn.exit.is_empty() || turn.finished || !turn.error.is_empty() { return None; }
    if !(turn.pending || turn.interrupted) { return None; } // only an unfinished turn is an interrupted one
    Some(Exit { status, at })
}

enum Crash { No, Recover, Fail(Exit) }

fn classify(t: &Task, api: &Tern) -> Crash {
    if runner_alive(t) { return Crash::No; } // the job that owns the task is still there
    match crash_evidence(t, api) {
        None => Crash::No,
        Some(e) if t.i("crashRetries") >= 1 => Crash::Fail(e),
        Some(_) => Crash::Recover,
    }
}

/// Look at a task whose agent is gone and act on the gate: start the one crash runner, or fail a second exit.
/// True when this pass did something (the caller then leaves the rest of its look alone).
pub fn consider(t: &Task, api: &Tern) -> bool {
    match classify(t, api) {
        Crash::No => false,
        Crash::Recover => spawn_claimed(JOB, t.s("id"), &[]),
        Crash::Fail(e) => { fail(t.s("id"), &e); true }
    }
}

fn fail(id: &str, e: &Exit) {
    let _ = update_wait(id, 10000, |t| {
        if t.s("stage") != "working" || t.s("agent") != "omp" || runner_alive(t) || t.i("crashRetries") < 1 { return Ok(Change::Keep); }
        let title = "The agent crashed again";
        let detail = format!("The agent's program exited with status {} at {} while the task was working. The board restarted it once in the same session and worktree, and its pane exited again with no clean exit recorded.", e.status, iso(e.at));
        let f = obj(json!({ "stage": "agent", "title": title, "detail": detail, "next": "Reply to the agent or delegate again to retry.", "agentCanFix": false, "auth": false }));
        t.put("stage", "failed"); t.put("msg", title);
        for (k, v) in failure_patch(&f) { t.insert(k, v); }
        Ok(Change::Write)
    });
}

/// The runner that resumes a crashed worker: the same pane, worktree and session, with no prompt sent, once.
pub fn crash_job(id: &str) {
    let mut take = false;
    let Ok(Some(t)) = claim(id, JOB, |t| {
        if t.s("stage") == "working" && t.s("agent") == "omp" && t.i("crashRetries") == 0 && enabled(t) { take = true; }
    }) else { return };
    let mut g = Guard::new(id);
    g.expect(&t, &[]);
    if take {
        let api = flow::task::h(&t);
        if let Some(e) = crash_evidence(&t, &api) {
            let session = t.t("session");
            if g.set(|t| { t.put("crashRetries", 1); t.put("crashAt", now()); t.put("crashStatus", e.status); }).is_ok() {
                if let Err(err) = start_agent(id, &mut g, "", Some(&session)) {
                    if !is_aborted(&err) {
                        let title = "Could not restart the agent after a crash";
                        let detail = format!("The agent's program exited with status {} at {}. Starting it again in the same session failed: {}", e.status, iso(e.at), err.msg);
                        let f = obj(json!({ "stage": "agent", "title": title, "detail": detail, "next": "Reply to the agent or delegate again to retry.", "agentCanFix": false, "auth": false }));
                        let _ = g.set(|t| { t.put("stage", "failed"); t.put("msg", title); for (k, v) in failure_patch(&f) { t.insert(k, v); } });
                    }
                }
            }
        }
    }
    release(id, false);
}
