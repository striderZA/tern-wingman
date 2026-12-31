//! Waiting for an omp launch to really come up (WNG-64 P2, WNG-15/20), bounded and at most one retry. A launch that
//! quits as it starts, whose pane closes, or that never reports the intended session within the timeout is a no-start:
//! the board checks that no live replacement is there, retries once in a fresh tab (never typing into the failed pane),
//! and otherwise abandons the failed pane and fails with a reason. A pane still holding an older or unrelated program is
//! reported before anything is typed into it. Only omp workers and reviewers use this; the Coordinator does not.
use crate::clock::{now, pause};
use crate::err::{Error, Res};
use crate::json::*;
use crate::tern::{inspect, Tern};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// One start: what was launched, in which board pane, for which omp session (a resume of an existing one or a new id).
pub struct Launch<'a> {
    pub kind: &'a str,
    pub pane: &'a str,
    pub session: &'a str,
    pub resume: bool,
    pub transcript: Option<&'a Path>,
}
/// What a start answered: the program is up, or a startup dialog blocks it (the prompt waits in the inbox).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reply { Up, Blocked }
/// The launch arguments with and without the board's hook arguments, and whether the hook is currently used. An
/// ordinary start falls back to the plain arguments once when Tern refuses the hook; the retry keeps the hook when
/// the program starts, so a recovered worker keeps its hook.
pub struct Args<'a> { pub with_hook: &'a [String], pub plain: &'a [String], pub hooked: bool }

enum NoStart { Quit(Option<i64>), Never(String), NoModel }
enum Wait { Ready, Occupied(String), NoStart(NoStart) }
enum Replacement { Mine, Foreign(String), Unknown, None }
#[derive(Clone)]
enum Foreground { Ours, Empty, Other(String), Unavailable(String, String) }

fn probe_foreground(api: &Tern, l: &Launch) -> Foreground {
    match api.foreground(l.pane) {
        Ok(Some(fg)) if crate::tern::api::is_agent_process(&fg, l.kind, l.session) => Foreground::Ours,
        Ok(Some(fg)) => {
            let name = fg.s("name").to_string();
            let argv: Vec<&str> = fg.arr("argv").iter().filter_map(|v| v.as_str()).collect();
            let what = if name.is_empty() { argv.first().copied().unwrap_or("another program").to_string() } else { name };
            Foreground::Other(what)
        }
        Ok(None) => Foreground::Empty,
        Err(e) => Foreground::Unavailable(e.code, e.message),
    }
}
fn is_shell(what: &str) -> bool {
    let f = what.rsplit(['/', '\\']).next().unwrap_or(what);
    let f = if f.len() > 4 && f.get(f.len() - 4..).is_some_and(|s| s.eq_ignore_ascii_case(".exe")) { &f[..f.len() - 4] } else { f };
    matches!(f.to_ascii_lowercase().as_str(), "sh" | "bash" | "zsh" | "fish" | "pwsh" | "powershell" | "cmd")
}

fn ms(name: &str, fallback: i64) -> i64 { std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(fallback) }

/// One `agent.start` call, shared by the worker, reviewer and picker launches. `agent_not_ready` is a startup dialog
/// (blocked, not failed); a busy, unchecked or already-running pane is reported at once; a hook refusal is tried once
/// without the hook arguments on the first attempt; the retry (`fresh`) is spent once in a fresh tab, never typing
/// into the failed pane and keeping the hook when the program starts.
pub fn start_once(api: &Tern, name: &str, kind: &str, pane: &str, a: &mut Args, fresh: bool) -> Res<(Reply, Vec<String>)> {
    loop {
        let pick = if a.hooked { a.with_hook } else { a.plain };
 match api.agent_start_ex(name, kind, pane, pick, 60000, fresh) {
 Ok(_) => return Ok((Reply::Up, pick.to_vec())),
 Err(e) if e.code == "agent_not_ready" => return Ok((Reply::Blocked, pick.to_vec())),
 Err(e) if e.code == "pane_busy" || e.code == "pane_unchecked" || e.code == "agent_running" || e.message.contains("still in use") => return Err(e.into()),
 // Only a refusal that names the hook may be tried without it, and only when Tern positively sees no process
 // and no agent in the pane: a timeout or an unanswered process probe must never launch a second copy.
 Err(e) if a.hooked && !fresh && (e.code == "agent_start_failed" || e.message.to_lowercase().contains("hook")) => {
 let empty = matches!(api.foreground(pane), Ok(None)) && api.agent_get(pane).ok().flatten().is_none();
 if !empty { return Err(e.into()); }
 a.hooked = false;
 continue;
 }
 Err(e) => return Err(e.into()),
 }
    }
}

/// Runs one launched start (`start(false)` asks Tern to launch, `start(true)` the single retry in a fresh tab) and
/// waits for positive readiness of the intended session within the bounded interval.
pub fn run(api: &Tern, l: &Launch, start: &mut dyn FnMut(bool) -> Res<Reply>) -> Res<Reply> {
    check_pane(api, l)?;
    let mark = mark_of(l.transcript);
    if matches!(start(false)?, Reply::Blocked) { return Ok(Reply::Blocked); }
    match wait(api, l, mark) {
        Wait::Ready => return Ok(Reply::Up),
        Wait::Occupied(what) => return Err(occupied_error(&what)),
        Wait::NoStart(_) => {}
    }
    match replacement(api, l, mark) {
        Replacement::Mine => return Ok(Reply::Up),
        Replacement::Foreign(what) => return Err(occupied_error(&what)),
        // Never close a tab whose state could not be confirmed: it may hold the live agent it could not see.
        Replacement::Unknown => return Err(Error::new(unconfirmed())),
        Replacement::None => {}
    }
    // One retry at most, in a fresh tab: never typed into the failed pane and never while a live replacement exists.
    let mark = mark_of(l.transcript);
    match start(true) {
        Err(e) => { let _ = api.agent_abandon(l.pane); return Err(e); }
        Ok(Reply::Blocked) => return Ok(Reply::Blocked),
        Ok(Reply::Up) => {}
    }
    match wait(api, l, mark) {
        Wait::Ready => Ok(Reply::Up),
        Wait::Occupied(what) => Err(occupied_error(&what)),
        Wait::NoStart(second) => {
            match replacement(api, l, mark) {
                Replacement::Mine => return Ok(Reply::Up),
                Replacement::Foreign(what) => return Err(occupied_error(&what)),
                // Unconfirmed means the tab may still hold a live program: leave it open and report that.
                Replacement::Unknown => return Err(Error::new(unconfirmed())),
                Replacement::None => {}
            }
            // Read the failed tab's screen while it is still open, then abandon it so the task is clean to retry.
            let err = no_start_error(api, l, second, 2);
            let _ = api.agent_abandon(l.pane);
            Err(err)
        }
    }
}

/// Refuse a pane that still holds a live agent or an unrelated program before Tern is asked to launch there. The ops
/// layer checks again right before it would type; this check gives the same answer when the flow talks to a peer.
fn check_pane(api: &Tern, l: &Launch) -> Res<()> {
    let Some(p) = api.pane_get(l.pane) else { return Ok(()); };
    if p.at("exited").is_object() { return Ok(()); } // dead block: ops closes it and opens a fresh tab
    if let Some(a) = api.agent_get(l.pane).ok().flatten() {
        let what = [a.s("name"), a.s("agent_status")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        return Err(occupied_error(&if what.is_empty() { "an agent".into() } else { format!("an agent ({what})") }));
    }
    match api.pane_inspect(l.pane) {
        Ok(info) => {
            if !info.b("listed") || info.b("exited") { return Ok(()); } // stale or dead: ops opens a fresh tab
            if let Some(what) = inspect::occupied(&info) { return Err(occupied_error(&what)); }
        }
        Err(e) if e.code == "no_window" => {}
        Err(e) => return Err(Error::new(format!("the board could not check its terminal before launching ({e}); nothing was typed. Try again when Tern answers."))),
    }
    Ok(())
}

fn wait(api: &Tern, l: &Launch, mark: Option<u64>) -> Wait {
    let timeout = ms("TERN_WINGMAN_LAUNCH_MS", 60_000).max(0);
    let step = ms("TERN_WINGMAN_LAUNCH_STEP_MS", 250).max(1);
    let probe_every = ms("TERN_WINGMAN_PROCESS_MS", 2500).max(1);
    let deadline = now() + timeout;
    let mut last_probe: Option<(i64, Foreground)> = None;
    loop {
        match api.pane_get(l.pane) {
            None => return Wait::NoStart(NoStart::Quit(None)),
            Some(p) if p.at("exited").is_object() => return Wait::NoStart(NoStart::Quit(p.at("exited").at("status").as_i64())),
            _ => {}
        }
        let note = match api.pane_inspect(l.pane) {
            Ok(info) => {
                if info.b("listed") && info.b("exited") { return Wait::NoStart(NoStart::Quit(None)); }
                if inspect::ready(&info, l.session, l.resume) { return Wait::Ready; }
                if l.resume && l.transcript.is_some_and(|f| activated_since(f, mark)) { return Wait::Ready; }
                if let Some(what) = inspect::foreign(&info, l.session) { return Wait::Occupied(what); }
                if inspect::no_model_selected(&info, l.session) { return Wait::NoStart(NoStart::NoModel); }
                if !info.b("listed") { "its terminal is no longer listed by Tern".into() } else { String::new() }
            }
            // With no window, Tern's public process list can confirm the intended program is running. A supported
            // null foreground is "nothing runs yet"; an unavailable probe is distinct and keeps the old compatibility path.
            Err(e) if e.code == "no_window" => {
                let at = now();
                if last_probe.as_ref().map(|(t, _)| at - *t >= probe_every).unwrap_or(true) { last_probe = Some((at, probe_foreground(api, l))); }
                match last_probe.as_ref().map(|(_, f)| f.clone()).unwrap_or(Foreground::Unavailable(String::new(), String::new())) {
                    Foreground::Ours => return Wait::Ready,
                    Foreground::Empty => "its program has not started in Tern's process list".into(),
                    Foreground::Other(what) if is_shell(&what) => "its launch's shell is still starting".into(),
                    Foreground::Other(what) => return Wait::Occupied(format!("{what} runs in its terminal")),
                    Foreground::Unavailable(code, _) if code == "unsupported_op" => return Wait::Ready,
                    Foreground::Unavailable(_, why) => format!("Tern did not say what runs in its terminal ({why})"),
                }
            }
            Err(_) => "Tern's window did not answer for its terminal".into(),
        };
        if now() >= deadline { return Wait::NoStart(NoStart::Never(note)); }
        pause(step.min((deadline - now()).max(1)) as u64);
    }
}

/// Was the intended omp session opened by this launch despite no matching live agent row (a late start)? A resumed
/// session writes `session_activation` when omp opens it; only a line written after this launch's mark counts.
fn replacement(api: &Tern, l: &Launch, mark: Option<u64>) -> Replacement {
    match api.pane_inspect(l.pane) {
        Ok(info) => {
            if inspect::live_match(&info, l.session, l.resume) || (l.resume && l.transcript.is_some_and(|f| activated_since(f, mark))) { return Replacement::Mine; }
            if let Some(what) = inspect::foreign(&info, l.session) { return Replacement::Foreign(what); }
            // No live agent row is the intended one: anything busy here is the launch that failed, not a replacement.
            Replacement::None
        }
        Err(e) if e.code == "no_window" => match probe_foreground(api, l) {
            Foreground::Ours => Replacement::Mine,
            Foreground::Empty => Replacement::None,
            Foreground::Other(what) if is_shell(&what) => Replacement::None,
            Foreground::Other(what) => Replacement::Foreign(format!("{what} runs in its terminal")),
            Foreground::Unavailable(_, _) => Replacement::Unknown,
        },
        Err(_) => Replacement::Unknown,
    }
}

fn mark_of(file: Option<&Path>) -> Option<u64> { file.and_then(|f| std::fs::metadata(f).ok().map(|m| m.len())) }

/// Does the transcript hold a `session_activation` written after `mark` (the file length before this launch)?
fn activated_since(file: &Path, mark: Option<u64>) -> bool {
    let start = mark.unwrap_or(0);
    let Ok(mut f) = std::fs::File::open(file) else { return false };
    let Ok(len) = f.metadata().map(|m| m.len()) else { return false };
    if len <= start || f.seek(SeekFrom::Start(start)).is_err() { return false; }
    let mut added = String::new();
    if f.read_to_string(&mut added).is_err() { return false; }
    added.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).any(|v| v.s("type") == "custom" && v.s("customType") == "session_activation")
}

fn occupied_error(what: &str) -> Error {
    Error::new(format!("its terminal is still in use: {what}. The board did not type the launch into it; end what is running there or close its terminal, then retry."))
}

fn unconfirmed() -> String {
    "the board could not confirm whether the agent came up after the launch; it did not start a second one. Look at its terminal, then reply or delegate again.".into()
}

fn no_start_error(api: &Tern, l: &Launch, r: NoStart, attempts: i64) -> Error {
    let timeout_s = (ms("TERN_WINGMAN_LAUNCH_MS", 60_000) + 999) / 1000;
    let who = if l.kind.is_empty() { "the agent's program" } else { l.kind };
    let tries = if attempts == 1 { "1 attempt".to_string() } else { format!("{attempts} attempts") };
    let mut msg = match r {
        NoStart::Quit(status) => format!("{who} quit as it started{} after {tries}", status.map(|s| format!(" (exit status {s})")).unwrap_or_default()),
        NoStart::Never(note) => format!("{who} did not come up within {timeout_s} seconds after {tries}{}", if note.is_empty() { String::new() } else { format!(" ({note})") }),
        NoStart::NoModel => format!("{who} started with no model selected after {tries}: no turn can run"),
    };
    let screen = crate::store::failures::strip_ansi(&api.pane_read(l.pane, "recent", Some(40)).unwrap_or_default());
    let tail = crate::finish::shared::last_lines(&screen, 8);
    if !tail.is_empty() { msg.push_str(&format!("\n\nThe last lines of its terminal:\n{tail}")); }
    Error::new(msg)
}
