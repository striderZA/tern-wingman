//! How the program is started and found again: the conversation id it is given, the standing rules, and the args of
//! its model, effort and resume. One match per question at most; the program's facts are in kinds/omp.rs. omp has a
//! turn-end hook (a one-file extension of the task's own) and a session file the board reads; it names its own
//! conversations by the id the board gives it, so no conversation has to be searched for.
use super::kinds::fill;
use super::read_turn::find_file;

use crate::util::uuid;
use std::fs;
use std::path::{Path, PathBuf};
use crate::err::Res;

/// A conversation id of the board's own choosing, where the program takes one (kinds.rs `session`).
pub fn new_session(kind: &str) -> Option<String> { super::kinds::kind(kind).filter(|a| !a.session.is_empty()).map(|_| uuid()) }
/// The arguments that start a new conversation: the id the board chose for it, and the program's own "a new one".
pub fn session_args(kind: &str, id: &str) -> Vec<String> { super::kinds::kind(kind).map(|a| if id.is_empty() { vec![] } else { fill(a.session, id) }).unwrap_or_default() }
pub fn fresh_args(kind: &str) -> Vec<String> { super::kinds::kind(kind).map(|a| fill(a.fresh, "")).unwrap_or_default() }
/// Launch arguments that keep the rules in force for the whole session. A program reads them from a file (kinds.rs
/// `standing`): a launch argument that holds line breaks is refused.
pub fn standing(kind: &str, text: &str, dir: &Path) -> Res<Vec<String>> {
    let Some(a) = super::kinds::kind(kind).filter(|a| !a.standing.is_empty()) else { return Ok(vec![]) };
    let f = dir.join("rules.md");
    fs::write(&f, text)?;
    Ok(fill(a.standing, &f.display().to_string()))
}
pub fn has_standing(kind: &str) -> bool { super::kinds::kind(kind).map(|a| !a.standing.is_empty()).unwrap_or(false) }
/// Where a conversation is saved: omp's `<agent dir>/sessions/<working folder>/<time>_<id>.jsonl`. The id is exact (a
/// lowercase UUID the board gave it with `--session-id`), so the folder it is kept in does not need to be worked out.
pub fn transcript(kind: &str, session: &str, cwd: &Path) -> Option<PathBuf> {
    if kind != "omp" || session.is_empty() || !session.chars().all(|c| c.is_ascii_hexdigit() || c == '-') { return None; }
    let want = format!("_{session}.jsonl");
    find_file(&super::skills::omp::agent_dir(&crate::store::files::user_home(), cwd).join("sessions"), &|n| n.ends_with(&want), 1).into_iter().next()
}
/// The conversation an omp in this folder is in now: the newest saved one that began or changed since `since`, whose own
/// header names the folder. That is how the board follows a coordinator's `/new` (omp opens a new file; the id it was given
/// is the old one). Side files (`__advisor.jsonl`) are not conversations.
pub fn latest_session(kind: &str, cwd: &Path, since: i64, _was: Option<&Path>) -> Option<String> {
    if kind != "omp" { return None; }
    let same = |a: &str, b: &str| a.replace('/', "\\").trim_end_matches('\\').eq_ignore_ascii_case(b.replace('/', "\\").trim_end_matches('\\'));
    let is_chat = |n: &str| n.strip_suffix(".jsonl").and_then(|x| x.rsplit_once('_')).is_some_and(|(t, id)| !t.is_empty() && id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
    let want = cwd.display().to_string();
    for f in find_file(&super::skills::omp::agent_dir(&crate::store::files::user_home(), cwd).join("sessions"), &is_chat, 1) {
        let at = std::fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
        if at.map(|m| m < since).unwrap_or(true) { break; }
        let head = super::read_turn::head_of(&f, 4096);
        let Some(h) = head.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).find(|v| v["type"] == "session") else { continue };
        if h["cwd"].as_str().is_some_and(|c| same(c, &want)) { return h["id"].as_str().map(String::from); }
    }
    None
}
pub fn find_session(kind: &str, cwd: &Path, since: i64, needle: &str) -> Option<String> { find_session_but(kind, cwd, since, needle, "") }
pub fn find_session_but(_kind: &str, _cwd: &Path, _since: i64, _needle: &str, _but: &str) -> Option<String> { None }
pub fn resume_args(kind: &str, id: &str) -> Vec<String> { super::kinds::kind(kind).map(|a| fill(a.resume, id)).unwrap_or_default() }
pub fn model_args(kind: &str, m: &str) -> Vec<String> { super::kinds::kind(kind).map(|a| fill(a.model, m)).unwrap_or_default() }
pub fn effort_args(kind: &str, e: &str) -> Vec<String> { super::kinds::kind(kind).map(|a| fill(a.effort, e)).unwrap_or_default() }
/// A turn-end hook's call back into the board (`turn-ended`, flow/turn.rs).
pub struct Hook { pub shim: String, pub id: String, pub role: String, pub token: String, pub round: i64, pub dir: PathBuf }
fn hook_command(h: &Hook) -> Vec<String> {
    let mut c = vec![h.shim.clone(), "turn-ended".into(), "--id".into(), h.id.clone(), "--role".into(), h.role.clone(), "--token".into(), h.token.clone()];
    if h.role == "reviewer" { c.extend(["--round".to_string(), h.round.to_string()]); }
    c
}
pub(crate) fn write_private(file: &Path, text: &str) -> Res<()> {
    let mut o = fs::OpenOptions::new();
    let mut f = crate::sys::private_mode(o.write(true).create(true).truncate(true)).open(file)?;
    std::io::Write::write_all(&mut f, text.as_bytes())?;
    Ok(())
}
/// The one-file extension of a task's own: on omp's `agent_end` it runs `turn-ended` once for the turn that ended,
/// with `{ session_id, transcript_path }` on its stdin. The user's own extensions and settings are not touched.
///  - `willContinue` (a turn that goes on by itself) is no end.
///  - A provider error omp retries by itself is held back: the next `agent_start` cancels it, so only an error the
///    retries did not mend is reported (omp's own words for it are in its session file).
///  - One end is reported once, whatever the number of `agent_end` events omp gives for it (keyed by its last reply).
///  - Only the session the extension first saw start is reported, not a side conversation of another file.
const EXTENSION: &str = r#"import { spawn } from "node:child_process";
const cmd = __CMD__;
const GRACE_MS = 3000;
const RETRYABLE = /overloaded|rate.?limit|too many requests|429|500|502|503|504|service.?unavailable|server.?error|internal.?error|network.?error|connection|fetch failed|upstream|socket hang up|timed? out|timeout|terminated|retry delay/i;
export default function (pi: any) {
  let root = "", timer: any, sent = "";
  const file = (ctx: any) => { try { return String(ctx?.sessionManager?.getSessionFile?.() || ""); } catch { return ""; } };
  const id = (ctx: any) => { try { return String(ctx?.sessionManager?.getSessionId?.() || ""); } catch { return ""; } };
  const report = (path: string, session: string, key: string) => {
    timer = undefined;
    if (key && key === sent) return;
    sent = key;
    try {
      const c = spawn(cmd[0], cmd.slice(1), { stdio: ["pipe", "ignore", "ignore"], detached: true, windowsHide: true });
      c.on("error", () => {}); c.stdin.on("error", () => {});
      c.stdin.end(JSON.stringify({ session_id: session, transcript_path: path })); c.unref();
    } catch {}
  };
  const start = (_e: any, ctx: any) => { root = file(ctx); };
  pi.on("session_start", start);
  pi.on("session_switch", start);
  pi.on("agent_start", () => { if (timer) { clearTimeout(timer); timer = undefined; } });
  pi.on("agent_end", (event: any, ctx: any) => {
    if (event?.willContinue === true) return;
    const path = file(ctx);
    if (root && path && path !== root) return;
    if (!root) root = path;
    const messages = Array.isArray(event?.messages) ? event.messages : [];
    const last = [...messages].reverse().find((m: any) => m?.role === "assistant");
    const key = last ? `${last.timestamp ?? ""}/${last.responseId ?? ""}/${last.stopReason ?? ""}` : "";
    if (timer) { clearTimeout(timer); timer = undefined; }
    if (last?.stopReason === "error" && RETRYABLE.test(String(last.errorMessage ?? ""))) {
      timer = setTimeout(() => report(path, id(ctx), key), GRACE_MS);
      timer.unref?.();
      return;
    }
    report(path, id(ctx), key);
  });
}
"#;
/// Launch arguments that make the program call `turn-ended` at every turn end.
pub fn hook_args(kind: &str, h: &Hook) -> Res<Option<Vec<String>>> {
    if kind != "omp" { return Ok(None); }
    let file = h.dir.join(format!("hook-{}.ts", h.role));
    write_private(&file, &EXTENSION.replace("__CMD__", &serde_json::to_string(&hook_command(h))?))?;
    Ok(Some(vec!["-e".into(), file.display().to_string()]))
}
pub fn has_hook(kind: &str) -> bool { kind == "omp" }
/// Whether the board can start a kind and follow its turns. omp has a turn-end hook; OpenCode has none and follows its
/// turns by Tern's agent state (the fallback, tern/ops.rs). Claude Code, Codex and pi stay gated until their adapters land.
/// A kind that is not ready is still a valid setting (kinds.rs); a task that would start it is refused (tern/ops.rs
/// `start`), never started as omp instead.
pub fn ready(kind: &str) -> bool { matches!(kind, "omp" | "opencode") }
