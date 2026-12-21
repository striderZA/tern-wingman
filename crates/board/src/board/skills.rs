//! The skills the text box offers, read for the loader (data.rs): of the agent the chat talks to, in the folder it runs
//! in (update/skills.rs names the task). Read again at most every few seconds while the list is wanted.
use crate::agents::skills::{offered, Skill};
use crate::json::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

/// How long a list read is used again.
const FRESH_MS: i64 = 5000;
static READ: LazyLock<Mutex<HashMap<(String, PathBuf), (i64, Vec<Skill>)>>> = LazyLock::new(Default::default);

/// The program and its folder of a task's agent ("task\t<id>").
fn whose(spec: &str) -> Option<(String, PathBuf)> {
    let (what, of) = spec.split_once('\t')?;
    match what {
        "task" => { let t = crate::store::tasks::get(of)?; Some((t.t("agent"), crate::store::repos::cwd_of(&t))) }
        _ => None,
    }
}
/// The list for `spec` (update/skills.rs: `wanted`), with the spec it is for (empty where that one is gone); None for
/// nobody.
pub fn read(spec: &str) -> Option<(String, Vec<Skill>)> {
    if spec.is_empty() { return None; }
    let Some((kind, dir)) = whose(spec) else { return Some((spec.to_string(), vec![])) };
    let now = crate::clock::now();
    let key = (kind.clone(), dir.clone());
    if let Some((at, list)) = READ.lock().unwrap().get(&key) { if now - at < FRESH_MS && now >= *at { return Some((spec.to_string(), list.clone())); } }
    let list = offered(&kind, &dir);
    READ.lock().unwrap().insert(key, (now, list.clone()));
    Some((spec.to_string(), list))
}
