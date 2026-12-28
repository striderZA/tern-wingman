//! A turn cut off by a restart: the agent comes back at its prompt (Tern resumes its session, or a reviewer crash
//! resumes it) with the turn it was in never finished, so no hook fires and the task would stay "working" or
//! "reviewing" until a person typed "continue". The board does that itself only when the unfinished turn has no
//! unknown side effect, for the worker and for the reviewer. omp writes a `session_activation` entry each time a
//! process opens the session, so a restart reads in the saved conversation as an activation that no message follows.
//! An agent at rest for a while, no turn-end event waiting, whose conversation ends that way and in an unfinished
//! turn, is told to continue. The words themselves are the next message, so it is said once; an agent that is only
//! idle while it waits on its own job has messages after its activation and is never told. If the cut-off turn was
//! aborted or left a tool call in flight, its side effect is unknown and continuing could run it twice: the board
//! does not send the words, it marks the task visibly for manual resume and leaves that choice to the human. A
//! restart cannot promise exactly-once execution.
use crate::clock::now;
use crate::flow;
use crate::json::*;
use crate::store::marks::pending_events;
use crate::store::tasks::{update_wait, Change};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// How long an agent is at rest before its unfinished turn is taken as cut off (a turn that just ended has its hook event).
const REST_MS: i64 = 20000;
/// A continue that has been sent (or queued) is not sent again before this.
const AGAIN_MS: i64 = 120000;
/// An agent Tern still calls working, whose conversation file has not been written to for this long, is taken as at rest.
const STALE_MS: i64 = 90000;
static RESTING: LazyLock<Mutex<HashMap<String, i64>>> = LazyLock::new(Default::default);

pub const WORDS: &str = "Your session was resumed after a restart and your last turn was cut off. Continue the task where you left off.";
/// What a resumed reviewer is told: its cut-off turn is the review, not the work itself.
pub const REVIEW_WORDS: &str = "Your session was resumed after a restart and your last turn was cut off. Continue your review where you left off, and save your verdict as the brief says.";
/// Shown on the task row instead of continuing a worker whose cut-off turn may have run a tool once already.
pub const MANUAL_WORDS: &str = "The agent was restored after a restart in the middle of a tool call. Its last action may already have run; check the work, then reply to continue.";
/// Shown when a resumed reviewer's cut-off turn may have run a tool once already.
pub const REVIEW_MANUAL_WORDS: &str = "The reviewer was restored after a restart in the middle of a tool call. Its last action may already have run; check its pane, then tell it to continue manually.";

/// The saved conversation (one JSON entry per line) holds a session activation that no message follows, after a
/// message of an earlier run: the process that was in a turn is gone and a new one has the session open.
pub fn opened_after_last_message(jsonl: &str) -> bool {
    let (mut activation, mut message, mut n) = (None, None, 0usize);
    for line in jsonl.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        match (v.s("type"), v.s("customType")) {
            ("message", _) => message = Some(n),
            ("custom", "session_activation") => activation = Some(n),
            _ => {}
        }
        n += 1;
    }
    matches!((activation, message), (Some(a), Some(m)) if a > m)
}

/// The saved conversation has a human `user` message after the latest session activation: someone answered in the
/// pane (or sent the agent words) after the restart. A Tern status that merely still says working writes nothing.
pub fn user_message_after_activation(jsonl: &str) -> bool {
    let mut reopened = false;
    let mut said = false;
    for line in jsonl.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        match (v.s("type"), v.s("customType")) {
            ("custom", "session_activation") => { reopened = true; said = false; }
            ("message", _) if reopened && v.at("message").s("role") == "user" => said = true,
            _ => {}
        }
    }
    said
}

fn review_key(id: &str) -> String { format!("{id}:reviewer") }
fn forget(key: &str) { RESTING.lock().unwrap().remove(key); }

pub fn continue_cut_off(rows: &[Obj], now_ms: i64) {
    for t in rows {
        let id = t.t("id");
        if t.b("archivedAt") || !flow::task::is_agent_task(t) { forget(&id); forget(&review_key(&id)); continue; }
        match t.s("stage") {
            "working" if t.b("session") && !t.b("pendingText") => {
                let pane = t.at("link").t("pane");
                let cut = Cut { key: &id, reviewer: false, kind: &t.t("agent"), pane: &pane, session: &t.t("session"), transcript: t.so("transcript").map(std::path::Path::new), sent: "cutoffSentAt", words: WORDS };
                continue_turn(t, now_ms, cut);
                forget(&review_key(&id));
            }
            "reviewing" | "reviewneeds" if t.at("link").at("reviewer").s("kind") == "omp" && !t.t("reviewSession").is_empty() && t.i("reviewCutoffManual") == 0 => {
                let key = review_key(&id);
                let (pane, session) = (t.at("link").at("reviewer").t("pane"), t.t("reviewSession"));
                let cut = Cut { key: &key, reviewer: true, kind: "omp", pane: &pane, session: &session, transcript: None, sent: "reviewCutoffSentAt", words: REVIEW_WORDS };
                continue_turn(t, now_ms, cut);
                forget(&id);
            }
            _ => { forget(&id); forget(&review_key(&id)); }
        }
    }
}

/// What to continue: the agent's pane, session and conversation, and the marker and words for its role.
struct Cut<'a> { key: &'a str, reviewer: bool, kind: &'a str, pane: &'a str, session: &'a str, transcript: Option<&'a std::path::Path>, sent: &'a str, words: &'a str }

/// Leave a task whose cut-off turn may already have run a tool visibly waiting for the human to resume it by hand.
fn mark_manual(id: &str, reviewer: bool) -> bool {
    let mut done = false;
    let _ = update_wait(id, 2000, |cur| {
        if reviewer {
            if !matches!(cur.s("stage"), "reviewing" | "reviewneeds") || cur.i("reviewCutoffManual") > 0 { return Ok(Change::Keep); }
            // The review runner owns its stage guard: leave the stage to review_once, which moves it to reviewneeds
            // while keeping the pane and runner alive, and show the words now.
            cur.put("reviewCutoffManual", now());
            cur.put("msg", REVIEW_MANUAL_WORDS.to_string());
        } else {
            if cur.s("stage") != "working" { return Ok(Change::Keep); }
            cur.put("stage", "asks"); cur.put("kind", "question");
            cur.put("msg", MANUAL_WORDS.to_string());
        }
        done = true;
        Ok(Change::Write)
    });
    done
}

/// Tell an agent at rest whose conversation was opened again after its last message, in an unfinished turn, to go on.
/// The worker is sent the board's usual tail; the reviewer is only told to continue its review. A pane Tern restored
/// can keep the "working" it had when the daemon died (no state change is heard for an omp that comes back idle):
/// then it is the conversation file that says nothing happens.
fn continue_turn(t: &Obj, now_ms: i64, c: Cut) {
    if c.pane.is_empty() || now_ms - t.i(c.sent) < AGAIN_MS { forget(c.key); return; }
    let api = flow::task::h(t);
    let Ok(Some(a)) = api.agent_get(c.pane) else { return };
    let at_rest = a.s("agent_status") == "idle" || a.s("agent_status") == "done";
    if !at_rest && a.s("agent_status") != "working" { forget(c.key); return; }
    let since = *RESTING.lock().unwrap().entry(c.key.to_string()).or_insert(now_ms);
    if now_ms - since < REST_MS || !pending_events(t).is_empty() { return; }
    let Some(turn) = crate::agents::installed::read_turn_of(c.kind, c.transcript, c.session, &crate::store::repos::cwd_of(t), false) else { return };
    // A kill is recorded by omp as an aborted turn (`interrupted`); the activation after it is what says a restart, not a person's stop, left it.
    if turn.finished || !turn.error.is_empty() { return; }
    let Some(file) = turn.file.as_ref() else { return };
    if !at_rest && !std::fs::metadata(file).and_then(|m| m.modified()).map(|m| m.elapsed().map(|e| e.as_millis() as i64 >= STALE_MS).unwrap_or(false)).unwrap_or(false) { return; }
    let Ok(text) = std::fs::read_to_string(file) else { return };
    if !opened_after_last_message(&text) { return; }
    let id = t.t("id");
    if turn.side_effect_unknown {
        let marked = mark_manual(&id, c.reviewer);
        if marked { forget(c.key); }
        return;
    }
    let mut mine = false;
    let _ = update_wait(&id, 2000, |cur| {
        let live = if c.reviewer { matches!(cur.s("stage"), "reviewing" | "reviewneeds") } else { cur.s("stage") == "working" };
        if !live || now_ms - cur.i(c.sent) < AGAIN_MS { return Ok(Change::Keep); }
        cur.put(c.sent, now()); mine = true; Ok(Change::Write)
    });
    if !mine { return; }
    if let Some(cur) = crate::store::tasks::get(&id) {
        if c.reviewer { let _ = crate::submit::hand(&flow::task::h(&cur), c.pane, c.words); }
        else { let _ = flow::send::deliver(&cur, &flow::send::with_tail(&cur, c.words), None, false); }
    }
    forget(c.key);
}

#[cfg(test)]
mod tests {
    use super::*;
    const START: &str = r#"{"type":"session"}
{"type":"custom","customType":"session_activation"}
{"type":"message","message":{"role":"user"}}
{"type":"message","message":{"role":"assistant"}}"#;
    #[test]
    fn an_idle_agent_waiting_on_its_own_job_gets_nothing() { assert!(!opened_after_last_message(START)); }
    #[test]
    fn a_session_opened_again_after_the_last_message_is_a_restart() { assert!(opened_after_last_message(&format!("{START}\n{{\"type\":\"custom\",\"customType\":\"session_activation\"}}"))); }
    #[test]
    fn once_a_message_follows_the_activation_it_is_no_longer_cut_off() { assert!(!opened_after_last_message(&format!("{START}\n{{\"type\":\"custom\",\"customType\":\"session_activation\"}}\n{{\"type\":\"message\",\"message\":{{\"role\":\"user\"}}}}"))); }
    #[test]
    fn a_kill_recorded_as_an_aborted_turn_is_still_a_restart_when_the_session_is_opened_after_it() {
        let killed = format!("{START}\n{{\"type\":\"message\",\"message\":{{\"role\":\"toolResult\",\"content\":[{{\"type\":\"text\",\"text\":\"[aborted]\"}}]}}}}\n{{\"type\":\"message\",\"message\":{{\"role\":\"assistant\",\"content\":[],\"stopReason\":\"aborted\"}}}}");
        assert!(!opened_after_last_message(&killed));
        assert!(opened_after_last_message(&format!("{killed}\n{{\"type\":\"custom\",\"customType\":\"session_activation\"}}")));
    }
    #[test]
    fn a_session_with_no_message_yet_is_not_a_restart() { assert!(!opened_after_last_message("{\"type\":\"custom\",\"customType\":\"session_activation\"}")); }
}
