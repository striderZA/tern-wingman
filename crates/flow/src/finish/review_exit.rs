//! A reviewer that exited before its verdict (WNG-64 P3): reconcile the exit with this attempt's verdict file first
//! (already written, or arriving within the settle window), so a verdict is processed once without rerunning review.
//! Only a confirmed omp crash, by the same gate as the worker (`hook::crash`), allows one guarded resume of the same
//! reviewer session in the same pane; a second exit fails through the existing review-failure path. omp reopens a
//! resumed session at its prompt without going on with the cut-off turn, so the board's cut-off continuation
//! (`finish/cut_off`) continues the reviewer's unfinished turn once when no tool side effect is unknown, without
//! re-sending the brief; an aborted or in-flight tool leaves it for manual resume instead. It does not review
//! the comparison picker or the Coordinator, and it never starts a new review round or re-sends the brief.
use super::review_brief::parse_verdict;
use crate::agents::{adapter, start, start_failed};
use crate::clock::now;
use crate::delegate::{launch_extras, ready};
use crate::err::Res;
use crate::json::*;
use crate::store::files::dir_of;
use crate::store::tasks::Task;
use crate::tern::Tern;
use std::path::Path;

fn sleep(ms: i64) { crate::clock::pause(ms.max(0) as u64); }

/// What one look at the attempt's verdict file found.
pub enum Seen { None, Verdict(Obj), Invalid(String) }
/// The current review attempt's verdict file and the exact target it must name (`head`, `earlier`, `used`).
pub struct Verdict<'a> { pub file: &'a Path, pub head: &'a str, pub earlier: Option<&'a [Value]>, pub used: &'a [String] }
impl Verdict<'_> {
    /// Read once: a verdict for this attempt, a wrong-commit file ignored (removed, so `None`), or no file.
    pub fn check(&self) -> Seen {
        if !self.file.exists() { return Seen::None; }
        match std::fs::read_to_string(self.file).map_err(crate::err::Error::from).and_then(|raw| parse_verdict(&raw, self.head, self.earlier, self.used)) {
            Ok(Some(rv)) => Seen::Verdict(rv),
            Ok(None) => { let _ = std::fs::remove_file(self.file); Seen::None }
            Err(e) => {
                let msg = crate::text::squash(&e.msg).chars().take(400).collect::<String>();
                Seen::Invalid(if msg.is_empty() { "no valid verdict".into() } else { msg })
            }
        }
    }
    /// Look until `until` or the pane disappears: a verdict already written (or arriving while a write completes)
    /// wins; an invalid file is retried until the window ends, then reported.
    pub fn wait(&self, api: &Tern, pane: &str, until: i64, step: i64, alive: &mut dyn FnMut() -> Res<()>) -> Res<Seen> {
        let mut bad = None;
        let mut paused = false;
        loop {
            alive()?; // a stop or abort is noticed while the verdict window is waited out
            if !paused && self.file.exists() { sleep(step.min(300)); paused = true; } // let the write complete
            match self.check() {
                Seen::Verdict(rv) => return Ok(Seen::Verdict(rv)),
                Seen::Invalid(e) => bad = Some(e),
                Seen::None => {}
            }
            let t = now();
            if t >= until || api.pane_get(pane).is_none() { return Ok(bad.map(Seen::Invalid).unwrap_or(Seen::None)); }
            sleep(step.min((until - t).max(1)));
        }
    }
}

/// A guarded resume of the same reviewer session in the same reviewer pane, after a confirmed crash before verdict.
pub struct Resume<'a> {
    pub t: &'a Task,
    pub api: &'a Tern,
    pub kind: &'a str,
    pub model: &'a str,
    pub effort: &'a str,
    pub access: &'a str,
    pub folder: &'a Path,
    pub pane: &'a str,
    pub name: &'a str,
    pub round: i64,
    pub session: &'a str,
}
/// Start the reviewer again with `--resume <session>` in the same pane (WNG-67 launch guard: positive readiness or one
/// fresh-tab retry after confirming no live replacement; an occupied pane is reported, never typed into). No brief is
/// typed again and the task's round, session, head and gate inputs are untouched.
pub fn resume(r: &Resume) -> Res<()> {
    let x = launch_extras(r.t, "reviewer", r.kind, r.round, "", Some(r.session))?;
    let transcript = adapter::transcript(r.kind, r.session, r.folder);
    let opts = |hook: Vec<String>| start::StartOpts {
        model: r.model.to_string(), effort: r.effort.to_string(), access: r.access.to_string(), resume: r.session.to_string(),
        extra: hook, folder: r.folder.to_path_buf(), ..Default::default()
    };
    let args_hook = start::start_args(r.kind, &opts(x.hook.clone()))?;
    let args_plain = if x.hook.is_empty() { args_hook.clone() } else { start::start_args(r.kind, &opts(vec![]))? };
    let mut args_state = ready::Args { with_hook: &args_hook, plain: &args_plain, hooked: !x.hook.is_empty() };
    let guarded = ready::Launch { kind: r.kind, pane: r.pane, session: r.session, resume: true, transcript: transcript.as_deref() };
    let mut start = |fresh: bool| -> Res<ready::Reply> { let (reply, _) = ready::start_once(r.api, r.name, r.kind, r.pane, &mut args_state, fresh)?; Ok(reply) };
    if let Err(e) = ready::run(r.api, &guarded, &mut start) {
        let log = dir_of(r.t.s("id")).join("runner.log");
        return Err(start_failed::say(&start_failed::Start { kind: r.kind, setting: "reviewer.agent", again: "retry the review" }, &e.msg, &log).into());
    }
    Ok(())
}
