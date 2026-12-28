//! Reading the end of a saved conversation, one reader per agent program: last message, error, tokens. Only the tail
//! is read: these files grow to many megabytes. Every reader fails soft and returns None.
use super::provider_error::provider_error;
use crate::json::*;
use crate::store::failures::is_auth_failure;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const TAIL: u64 = 768 * 1024;
/// The last `bytes` of a file as JSON lines (a cut first line is left out).
pub fn tail_lines(file: &Path, bytes: u64) -> std::io::Result<Vec<Value>> {
    let size = std::fs::metadata(file)?.len();
    let len = size.min(bytes);
    let mut f = std::fs::File::open(file)?;
    f.seek(SeekFrom::Start(size - len))?;
    let mut buf = vec![0u8; len as usize];
    f.read_exact(&mut buf)?;
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<&str> = text.split('\n').collect();
    if len < size && !lines.is_empty() { lines.remove(0); }
    Ok(lines.into_iter().filter(|l| !l.is_empty()).filter_map(|l| serde_json::from_str(l).ok()).collect())
}
pub fn head_of(file: &Path, bytes: usize) -> String {
    let Ok(mut f) = std::fs::File::open(file) else { return String::new() };
    let mut buf = vec![0u8; bytes];
    let n = f.read(&mut buf).unwrap_or(0);
    String::from_utf8_lossy(&buf[..n]).into_owned()
}
/// A timestamp as milliseconds; 0 when it is not one.
pub fn when(ts: &Value) -> i64 {
    match ts {
        Value::String(s) => chrono::DateTime::parse_from_rfc3339(s).map(|d| d.timestamp_millis()).unwrap_or(0),
        Value::Number(n) => n.as_f64().unwrap_or(0.0) as i64,
        _ => 0,
    }
}
/// Does a saved conversation hold these words, written since a moment? The longest line of the text stands for it.
/// Read back as far as that moment, however much was written since. A program's note that the words wait in its
/// queue (Claude Code: `queue-operation`) is not the program taking them.
pub fn holds(file: &Path, text: &str, since: i64) -> std::io::Result<bool> {
    let mut lines: Vec<&str> = text.split('\n').map(|l| l.trim()).collect();
    lines.sort_by_key(|l| std::cmp::Reverse(l.chars().count()));
    let line: String = lines.first().map(|l| l.chars().take(80).collect()).unwrap_or_default();
    if line.is_empty() { return Ok(false); }
    let kept = { let s = serde_json::to_string(&line).unwrap_or_default(); s[1..s.len() - 1].to_string() };
    // Letters every way of writing the line down keeps as they are: only the lines that have them are read as JSON.
    let mut plain = String::new();
    let mut cur = String::new();
    for c in line.chars().chain(std::iter::once('\0')) {
        if c.is_ascii_alphanumeric() || c == ' ' { cur.push(c); } else { if cur.len() >= 8 && cur.len() > plain.len() { plain = cur.clone(); } cur.clear(); }
    }
    let size = std::fs::metadata(file)?.len();
    let mut f = std::fs::File::open(file)?;
    let mut bytes = TAIL;
    loop {
        let len = size.min(bytes);
        f.seek(SeekFrom::Start(size - len))?;
        let mut buf = vec![0u8; len as usize];
        f.read_exact(&mut buf)?;
        let cut = if len < size { buf.iter().position(|b| *b == b'\n') } else { None };
        if len < size && cut.is_none() { bytes *= 4; continue; }
        let start = cut.map(|c| c + 1).unwrap_or(0);
        let text = String::from_utf8_lossy(&buf[start..]);
        let mut oldest: Option<i64> = None;
        for l in text.split('\n') {
            if l.is_empty() { continue; }
            if oldest.is_none() { oldest = serde_json::from_str::<Value>(l).ok().map(|e| when(e.at("timestamp"))).filter(|t| *t != 0); }
            if !plain.is_empty() && !l.contains(&plain) { continue; }
            let Ok(e) = serde_json::from_str::<Value>(l) else { continue };
            if e.s("type") != "queue-operation" && when(e.at("timestamp")) >= since - 2000 && e.to_string().contains(&kept) { return Ok(true); }
        }
        if len >= size || oldest.map(|o| o < since - 2000).unwrap_or(false) { return Ok(false); }
        bytes *= 4;
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Usage { #[serde(rename = "in")] pub inp: f64, pub out: f64, pub context: f64, pub window: Option<f64> }
/// What every reader returns. `finished`: a complete assistant message ends the file. `pending`: a tool call or a
/// partial message does. `interrupted`: the human stopped it. `error`: the program recorded an API, login or limit
/// error; `passing`: the error is the provider's and waiting may fix it, `reason` says which. `began`: when the turn this
/// ends was started (the time of the last prompt in the part read; 0: none there).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Turn {
    pub id: String, pub pos: i64, pub began: i64, pub said: String, pub stop: String, pub error: String,
    /// omp's own exit marker for the current run (`session_exit`: "normal" for a deliberate quit, "signal" for a
    /// hangup); empty when absent. A later `session_activation` (a resumed process) clears an earlier run's marker.
    pub exit: String,
    pub finished: bool, pub pending: bool, pub interrupted: bool, pub usage: Option<Usage>, pub model: String,
    /// An unfinished turn was cut off while a tool call may have been running or after an unclean tool result, so
    /// continuing it could repeat a side effect that is not known to have happened only once. Only omp sets this,
    /// from its own `toolUse` stop, an `aborted` assistant/toolResult, or a pending assistant tool call.
    pub side_effect_unknown: bool,
    pub auth: bool, pub passing: bool, pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub file: Option<PathBuf>,
}
/// The provider's side of an error, decided once the turn is read.
fn judge(mut t: Turn, code: &str, status: i64) -> Turn {
    if t.error.is_empty() { return t; }
    let pe = provider_error(&t.error, code, status);
    t.auth = pe.auth || is_auth_failure(&t.error);
    t.passing = pe.passing && !t.auth;
    t.reason = if t.passing { pe.reason } else { String::new() };
    t
}
fn texts(content: &Value) -> String {
    match content { Value::String(s) => s.clone(), Value::Array(a) => a.iter().filter(|c| c.s("type") == "text").map(|c| c.t("text")).collect::<Vec<_>>().join(""), _ => String::new() }
}
/// omp: one `message` line per entry. An assistant entry ends with a `stopReason`: `stop` and `length` end a turn,
/// `toolUse` goes on, `aborted` is the human's stop, `error` carries `errorMessage` and the provider's `errorStatus`.
/// Lines of other types (`custom`, `title`, model and thinking changes) are not part of what was said.
pub fn read_omp(file: &Path, bytes: u64) -> Option<Turn> {
    let rows = tail_lines(file, bytes).ok()?;
    let mut last: Option<(bool, &Value)> = None; // (said by the agent, entry)
    let (mut usage, mut model, mut latest, mut began, mut exit) = (None::<(f64, f64)>, String::new(), String::new(), 0, String::new());
    // Tool calls of the current assistant batch whose results are not saved yet. omp writes one result per call as
    // each finishes, so an earlier clean result must not hide a later call still running or lost by a restart.
    let mut pending_calls: HashSet<String> = HashSet::new();
    for e in &rows {
        // The program's own record that it ended: a deliberate quit (`normal`) or a hangup (`signal`). An exit that
        // writes no marker (a hard kill) leaves this empty. A resumed process starts a new run, so an earlier run's
        // marker is not this run's.
        if e.s("type") == "custom" && e.s("customType") == "session_activation" {
            exit.clear();
            continue;
        }
        if e.s("type") == "custom" && e.s("customType") == "session_exit" {
            exit = if !e.s("kind").is_empty() { e.t("kind") } else if !e.s("reason").is_empty() { e.t("reason") } else { "session_exit".into() };
            continue;
        }
        let m = e.at("message");
        if e.s("type") != "message" || !m.is_object() { continue; }
        match m.s("role") {
            "assistant" => {
                last = Some((true, e));
                pending_calls.clear();
                pending_calls.extend(tool_call_ids(m.at("content")));
                let tx = texts(m.at("content")).trim().to_string();
                if !tx.is_empty() { latest = tx; }
                if m.at("usage").is_object() { let u = m.at("usage"); usage = Some((u.f("input") + u.f("cacheRead") + u.f("cacheWrite"), u.f("output"))); }
                if m.b("model") { model = m.t("model"); }
            }
            "user" => { last = Some((false, e)); pending_calls.clear(); began = when(e.at("timestamp")); }
            "toolResult" => {
                last = Some((false, e));
                let id = m.t("toolCallId");
                if !id.is_empty() { pending_calls.remove(&id); }
            }
            _ => {}
        }
    }
    let (said_by_agent, e) = last?;
    let u = usage.filter(|(i, o)| *i > 0.0 || *o > 0.0).map(|(i, o)| Usage { inp: i, out: o, context: i + o, window: None });
    let base = Turn { pos: when(e.at("timestamp")), began, usage: u, model, id: e.t("id"), exit, ..Default::default() };
    let m = e.at("message");
    if !said_by_agent {
        // `isError` is also set for an ordinary command that exited non-zero; only an aborted result is unfinished.
        let unclean_result = m.s("role") == "toolResult" && texts(m.at("content")).contains("[aborted]");
        return Some(Turn { pending: true, said: latest, side_effect_unknown: unclean_result || !pending_calls.is_empty(), ..base });
    }
    let text = texts(m.at("content")).trim().to_string();
    let stop = m.t("stopReason");
    Some(match stop.as_str() {
        "error" => { let err = if m.b("errorMessage") { m.t("errorMessage") } else if !text.is_empty() { text.clone() } else { "error".into() }; judge(Turn { said: text, stop: "error".into(), error: err, ..base }, "", m.i("errorStatus")) }
        "aborted" => Turn { said: text, stop: "interrupted".into(), interrupted: true, side_effect_unknown: true, ..base },
        "stop" | "length" => Turn { said: text, stop: stop.clone(), finished: true, ..base },
        _ => Turn { pending: true, said: text, side_effect_unknown: stop == "toolUse" || has_tool_call(m.at("content")), ..base },
    })
}
/// An assistant message that asks for a tool (omp writes `toolUse` as its stop reason and a `toolCall` element).
fn has_tool_call(content: &Value) -> bool {
    matches!(content, Value::Array(a) if a.iter().any(|c| { let t = c.s("type").to_ascii_lowercase(); t == "toolcall" || t == "tool_use" || t == "tooluse" }))
}
fn tool_call_ids(content: &Value) -> Vec<String> {
    match content {
        Value::Array(a) => a.iter().filter_map(|c| {
            let t = c.s("type").to_ascii_lowercase();
            (t == "toolcall" || t == "tool_use" || t == "tooluse").then(|| c.t("id")).filter(|id| !id.is_empty())
        }).collect(),
        _ => Vec::new(),
    }
}
/// The end of a conversation, by this program's reader (kinds.rs `reads_turn`).
pub fn read_turn(kind: &str, file: &Path, bytes: u64) -> Option<Turn> {
    match kind { "omp" => read_omp(file, bytes), _ => None }
}
/// A file whose name passes `test`, anywhere under a folder (`depth` levels below it), newest first.
pub fn find_file(root: &Path, test: &dyn Fn(&str) -> bool, depth: usize) -> Vec<PathBuf> {
    fn walk(dir: &Path, d: usize, test: &dyn Fn(&str) -> bool, hits: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) { if d > 0 { walk(&p, d - 1, test, hits); } }
            else if test(&e.file_name().to_string_lossy()) { hits.push(p); }
        }
    }
    let mut hits = vec![];
    walk(root, depth, test, &mut hits);
    let mtime = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    hits.sort_by(|a, b| mtime(b).cmp(&mtime(a)));
    hits
}
