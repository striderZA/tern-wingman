//! Reading the end of a saved conversation, one reader per agent program: last message, error, tokens. Only the tail
//! is read: these files grow to many megabytes. Every reader fails soft and returns None.
use crate::json::*;
use serde::{Deserialize, Serialize};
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
    pub finished: bool, pub pending: bool, pub interrupted: bool, pub usage: Option<Usage>, pub model: String,
    pub auth: bool, pub passing: bool, pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub file: Option<PathBuf>,
}
/// The end of a saved conversation, by the program's reader. None for a program with no reader (kinds.rs `reads_turn`).
pub fn read_turn(_kind: &str, _file: &Path, _bytes: u64) -> Option<Turn> { None }
