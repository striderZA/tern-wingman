//! The tokens a saved conversation has used so far: everything the model read and wrote, every request of the
//! conversation added up, as the provider counts it (what a request read again from the cache too). A conversation
//! file only grows, so it is read on from where the last count stopped: `state` is what the counter gave back the
//! time before ({ at: the byte it read to, n: the tokens so far }).
use crate::json::*;
use std::io::{BufRead, Seek, SeekFrom};
use std::path::Path;

/// The whole lines written since byte `at`, and where they end. A last line still being written waits.
fn grown(file: &Path, at: u64) -> std::io::Result<(Vec<Value>, u64)> {
    let size = std::fs::metadata(file)?.len();
    let at = if size < at { 0 } else { at };
    if size == at { return Ok((vec![], at)); }
    let mut f = std::io::BufReader::with_capacity(64 << 10, std::fs::File::open(file)?);
    f.seek(SeekFrom::Start(at))?;
    // One line at a time: a long conversation is read in its own lines' size, not in one piece of the whole file.
    let (mut rows, mut end, mut line) = (vec![], at, Vec::new());
    loop {
        line.clear();
        let n = f.read_until(b'\n', &mut line)?;
        if n == 0 || line.last() != Some(&b'\n') { break; }
        end += n as u64;
        if let Ok(v) = serde_json::from_slice::<Value>(&line) { rows.push(v); }
    }
    Ok((rows, end))
}
fn from(file: &Path, state: &Value) -> Obj {
    let size = std::fs::metadata(file).map(|m| m.len()).unwrap_or(0) as f64;
    if state.is_object() && size >= state.f("at") { state.as_object().cloned().unwrap_or_default() } else { Obj::new() }
}
/// omp writes each reply once, with its own use.
pub fn omp_tokens(file: &Path, state: &Value) -> std::io::Result<Value> {
    let s = from(file, state);
    let mut n = s.f("n");
    let (rows, at) = grown(file, s.f("at") as u64)?;
    for e in rows {
        let m = e.at("message");
        if e.s("type") == "message" && m.s("role") == "assistant" && m.at("usage").is_object() {
            let u = m.at("usage");
            n += u.f("input") + u.f("cacheRead") + u.f("cacheWrite") + u.f("output");
        }
    }
    Ok(json!({ "at": at, "n": n }))
}
/// This program's counter, where it has one (kinds.rs `tokens`).
pub fn tokens(kind: &str, file: &Path, state: &Value) -> Option<Value> {
    match kind { "omp" => omp_tokens(file, state).ok(), _ => None }
}
