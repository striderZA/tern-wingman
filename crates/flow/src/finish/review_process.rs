//! The reviewer's public Tern process state, cached between looks. Tern's registry can lag or lose an agent row while
//! its omp process is still alive; a supported null foreground (nothing running) is kept apart from an unavailable
//! probe, and a foreground process is never taken as proof that the brief started a turn.
use super::shared::ms;
use crate::clock::now;
use crate::json::*;
use crate::tern::Tern;

#[derive(Clone)]
pub enum Live { Ours, NoProcess, Other(String), Unavailable }

fn probe(api: &Tern, pane: &str, kind: &str, session: &str) -> Live {
    match api.foreground(pane) {
        Ok(Some(fg)) if crate::tern::api::is_agent_process(&fg, kind, session) => Live::Ours,
        Ok(Some(fg)) => Live::Other(if fg.s("name").is_empty() { "another program".into() } else { fg.s("name").to_string() }),
        Ok(None) => Live::NoProcess,
        Err(_) => Live::Unavailable,
    }
}

pub struct Watch { cache: Option<(i64, Live)> }

impl Watch {
    pub fn new() -> Self { Watch { cache: None } }

    pub fn get(&mut self, api: &Tern, pane: &str, kind: &str, session: &str, force: bool) -> Live {
        let at = now();
        let every = ms("TERN_WINGMAN_PROCESS_MS", 15_000).max(1);
        if !force {
            if let Some((t, v)) = &self.cache {
                if at - *t < every { return v.clone(); }
            }
        }
        let v = probe(api, pane, kind, session);
        self.cache = Some((at, v.clone()));
        v
    }
}

/// Whether Tern's window currently reports the intended review agent working or blocked, even when the board's
/// registry row is stale or missing. No window is simply false (the process probe and transcript still apply).
pub fn window_working(api: &Tern, pane: &str, session: &str) -> bool {
    let Ok(info) = api.pane_inspect(pane) else { return false };
    if !info.b("listed") || info.b("exited") { return false; }
    info.arr("agents").iter().any(|row| {
        let state = row.s("state");
        let live = !state.is_empty() && state != "exited";
        let mine = session.is_empty() || row.s("omp_session_file").ends_with(&format!("_{session}.jsonl"));
        live && mine && matches!(state, "working" | "blocked")
    })
}
pub fn lost_error(live: Live) -> String {
    match live {
        Live::Ours => "the reviewer runs but has not taken its brief".into(),
        Live::NoProcess => "the reviewer did not start: its process is not running and its brief sits unsent in its box".into(),
        Live::Other(what) => format!("the reviewer did not start: its terminal now runs {what}, not its brief"),
        Live::Unavailable => "the reviewer did not start: its brief sits unsent in its box".into(),
    }
}
