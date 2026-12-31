//! Evidence the reviewer named in its verdict, as the task panel shows it: a URL to try, or a file in the task's
//! artifacts folder. Paths outside that folder, hidden names and duplicates are ignored.
use crate::json::*;
use std::path::Path;

pub fn kept_evidence(art: &Path, listed: &Value) -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    let clean = |v: &Value, max: usize| text(v).chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string();
    listed.as_array().map(|a| a.as_slice()).unwrap_or(&[]).iter().filter_map(|a| {
        if !a.is_object() { return None; }
        let (caption, detail) = (clean(a.at("caption"), 160), clean(a.at("detail"), 600));
        let url = a.s("url");
        if url.starts_with("http://") || url.starts_with("https://") {
            if !seen.insert(url.to_string()) { return None; }
            return Some(json!({ "url": url, "link": url, "caption": if caption.is_empty() { "Try the work".into() } else { caption }, "detail": detail }));
        }
        let file = a.s("file");
        let plain = !file.is_empty() && !file.contains('/') && !file.contains('\\') && !file.starts_with('.') && !file.chars().any(|c| c.is_control());
        let path = art.join(file);
        if !plain || !path.is_file() || !seen.insert(path.display().to_string()) { return None; }
        Some(json!({ "file": file, "link": path.display().to_string(), "caption": if caption.is_empty() { file.to_string() } else { caption }, "detail": detail }))
    }).collect()
}
