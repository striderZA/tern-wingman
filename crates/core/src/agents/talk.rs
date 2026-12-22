//! The text of a saved conversation: what was said to the program and what it said back, oldest first. Only words: no tool
//! call, no tool's output, no thinking. It is what the board shows of a chat (the box and the task panel). omp's session
//! file has one `message` line per entry (read_turn.rs); the entries that are not messages are not part of what was said.
use super::read_turn::{tail_lines, when, TAIL};
use crate::json::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

#[derive(Clone, Debug, PartialEq)]
pub struct Said { pub you: bool, pub text: String, pub at: i64 }
/// What the conversation says when a turn was stopped.
pub const STOPPED: &str = "Stopped: interrupted before it finished.";
fn text_of(c: &Value) -> String {
    match c { Value::String(s) => s.trim().to_string(), Value::Array(a) => a.iter().filter(|x| x.s("type") == "text").map(|x| x.t("text")).collect::<String>().trim().to_string(), _ => String::new() }
}
/// Two entries in a row from the same side with the same words are one.
fn add(out: &mut Vec<Said>, you: bool, text: &str, at: i64) {
    let t = text.trim();
    if t.is_empty() || out.last().map(|l| l.you == you && l.text == t).unwrap_or(false) { return; }
    out.push(Said { you, text: t.to_string(), at });
}
/// Text pasted in arrives wrapped in a tag: taken off where the prompt is that one paste and nothing else.
pub fn unwrap_paste(s: &str) -> String {
    let t = s.trim();
    if let (Some(open_end), true) = (t.strip_prefix("<pasted_content").and_then(|r| r.find('>')), t.ends_with('>')) {
        let inner_start = "<pasted_content".len() + open_end + 1;
        if let Some(close) = t.rfind("</pasted_content") { if close >= inner_start && t[close..].find('>') == Some(t.len() - close - 1) { return t[inner_start..close].trim().to_string(); } }
    }
    t.to_string()
}
/// omp: `message` entries with the role `user` or `assistant`. A tool's result is not said by either; an assistant entry
/// that tool calls end has no text of its own. A turn the human stopped says so.
fn omp_talk(rows: &[Value]) -> Vec<Said> {
    let mut out = vec![];
    for e in rows {
        let (m, at) = (e.at("message"), when(e.at("timestamp")));
        if e.s("type") != "message" || !m.is_object() { continue; }
        match m.s("role") {
            "user" => add(&mut out, true, &unwrap_paste(&text_of(m.at("content"))), at),
            "assistant" => { add(&mut out, false, &text_of(m.at("content")), at); if m.s("stopReason") == "aborted" { add(&mut out, false, STOPPED, at); } }
            _ => {}
        }
    }
    out
}
fn reader(kind: &str) -> Option<fn(&[Value]) -> Vec<Said>> { match kind { "omp" => Some(omp_talk), _ => None } }
/// Whether a program's conversation can be read for its text.
pub fn can_read_talk(kind: &str) -> bool { reader(kind).is_some() }

// Read again only when the file changed, and a conversation's file is looked for once: the board asks on every beat.
static FILES: LazyLock<Mutex<HashMap<String, PathBuf>>> = LazyLock::new(Default::default);
static READ: LazyLock<Mutex<HashMap<PathBuf, (std::time::SystemTime, u64, Vec<Said>)>>> = LazyLock::new(Default::default);
const FAR: u64 = 6 * 1024 * 1024;
/// The end of a conversation's text: the last `keep` things said, or None where nothing can be read. Never fails.
pub fn talk_of(kind: &str, file: Option<&Path>, session: &str, cwd: &Path, keep: usize) -> Option<Vec<Said>> {
    let read = reader(kind)?;
    let mut f = file.filter(|f| f.exists()).map(|f| f.to_path_buf());
    let key = format!("{kind}|{session}|{}", cwd.display());
    if f.is_none() && !session.is_empty() {
        let mut files = FILES.lock().ok()?;
        f = files.get(&key).filter(|p| p.exists()).cloned().or_else(|| { let found = super::adapter::transcript(kind, session, cwd); if let Some(p) = &found { files.insert(key.clone(), p.clone()); } found });
    }
    let f = f?;
    let st = std::fs::metadata(&f).ok()?;
    let (mtime, size) = (st.modified().ok()?, st.len());
    if let Some((m, s, list)) = READ.lock().ok()?.get(&f) { if *m == mtime && *s == size { return Some(tail_of(list, keep)); } }
    // The end of the file is read; where that holds little of what was said, a longer end is.
    let mut list = read(&tail_lines(&f, TAIL).ok()?);
    if list.len() < keep && size > TAIL { list = read(&tail_lines(&f, FAR).ok()?); }
    let mut cache = READ.lock().ok()?;
    if cache.len() > 200 { cache.clear(); }
    cache.insert(f, (mtime, size, list.clone()));
    Some(tail_of(&list, keep))
}
fn tail_of(list: &[Said], keep: usize) -> Vec<Said> { list[list.len().saturating_sub(keep)..].to_vec() }
