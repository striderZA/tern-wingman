//! A turn cut off by a restart: the agent comes back at its prompt (Tern resumes its session) with the turn it was in
//! never finished, so no hook fires and the task would stay "working" until a person typed "continue". The board does
//! that itself. omp writes a `session_activation` entry each time a process opens the session, so a restart reads in
//! the saved conversation as an activation that no message follows. An agent at rest for a while, no turn-end event
//! waiting, whose conversation ends that way and in an unfinished turn, is told to continue. The words themselves are
//! the next message, so it is said once; an agent that is only idle while it waits on its own job has messages after
//! its activation and is never told.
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

pub fn continue_cut_off(rows: &[Obj], now_ms: i64) {
    for t in rows {
        let id = t.t("id");
        if t.s("stage") != "working" || !flow::task::is_agent_task(t) || t.b("archivedAt") || !t.b("session") || t.b("pendingText") || now_ms - t.i("cutoffSentAt") < AGAIN_MS { RESTING.lock().unwrap().remove(&id); continue; }
        let Ok(Some(a)) = flow::task::h(t).agent_get(t.at("link").s("pane")) else { continue };
        // A pane Tern restored can keep the "working" it had when the daemon died (no state change is heard for an omp that
        // comes back idle): then it is the conversation file that says nothing happens (below).
        let at_rest = a.s("agent_status") == "idle" || a.s("agent_status") == "done";
        if !at_rest && a.s("agent_status") != "working" { RESTING.lock().unwrap().remove(&id); continue; }
        let since = *RESTING.lock().unwrap().entry(id.clone()).or_insert(now_ms);
        if now_ms - since < REST_MS || !pending_events(t).is_empty() { continue; }
        let Some(turn) = crate::agents::installed::read_turn_of(t.s("agent"), t.so("transcript").map(std::path::Path::new), t.s("session"), &crate::store::repos::cwd_of(t), false) else { continue };
        // A kill is recorded by omp as an aborted turn (`interrupted`); the activation after it is what says a restart, not a person's stop, left it.
        if turn.finished || !turn.error.is_empty() { continue; }
        let Some(file) = turn.file.as_ref() else { continue };
        if !at_rest && !std::fs::metadata(file).and_then(|m| m.modified()).map(|m| m.elapsed().map(|e| e.as_millis() as i64 >= STALE_MS).unwrap_or(false)).unwrap_or(false) { continue; }
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        if !opened_after_last_message(&text) { continue; }
        let mut mine = false;
        let _ = update_wait(&id, 2000, |c| { if c.s("stage") != "working" || now_ms - c.i("cutoffSentAt") < AGAIN_MS { return Ok(Change::Keep); } c.put("cutoffSentAt", now()); mine = true; Ok(Change::Write) });
        if !mine { continue; }
        if let Some(cur) = crate::store::tasks::get(&id) { let _ = flow::send::deliver(&cur, &flow::send::with_tail(&cur, WORDS), None, false); }
        RESTING.lock().unwrap().remove(&id);
    }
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
