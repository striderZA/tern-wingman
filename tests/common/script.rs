//! The scripted agent: what an agent in a pane does with a prompt, as v1.0.0's fake agents did. Each prompt plays the next
//! step of the script for its role (worker; reviewer for a name ending in -r; picker for -pick; the coordinator): it
//! writes files, commits, writes the closing note, the plan, the comparison, the report or the verdict where the board
//! tells an agent to, and sets its status. A step's `then` is the rest of the same turn, played by `go_on`. Not ported
//! from v1.0.0: the recorded turn endings and turn-end hooks (tests/fixtures/endings), and the agents' conversation files.
use super::worktrees::git;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tw_flow::json::*;

fn text_of(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }
fn write(path: &Path, body: &str) { if let Some(d) = path.parent() { let _ = std::fs::create_dir_all(d); } let _ = std::fs::write(path, body); }
fn task_dir(id: &str) -> PathBuf { let mut p = tw_flow::store::files::data_dir().join("tasks"); for part in id.split('/') { p.push(part); } p }
/// The task the agent was told it is on (its first prompt's task line), if that task has a folder on the board.
fn told(first: &str) -> Option<PathBuf> {
    let id = regex::Regex::new(r"^Work board task (\S+),").unwrap().captures(first)?[1].to_string();
    let dir = task_dir(&id);
    dir.join("task.json").exists().then_some(dir)
}
/// The role the agent plays, by its name: the coordinator, the picker (`-pick`), a reviewer (`-r`), else a worker.
fn role_of(name: &str) -> &'static str {
    if name.contains("coordinator") { "coordinator" }
    else if regex::Regex::new(r"-pick(-\d+)?$").unwrap().is_match(name) { "picker" }
    else if regex::Regex::new(r"-r(-\d+)?$").unwrap().is_match(name) { "reviewer" }
    else { "worker" }
}
/// The default step of a role when its script has run out: a worker's note, a reviewer's pass, a picker's pick.
fn default_step(role: &str) -> Value {
    match role {
        "picker" => json!({ "comparison": { "pick": "A", "why": "A does all of it with the smallest change." } }),
        "reviewer" => json!({ "verdict": { "meets": true, "findings": [], "text": "Looks right. Nothing found." } }),
        "coordinator" => json!({}),
        _ => json!({ "note": "Done." }),
    }
}

/// One scripted turn for the agent in pane `pi`, answering `prompt`. `st` is the Tern world; `script` the turns by role.
pub fn play(st: &mut Value, script: &mut Value, pi: usize, prompt: &str) {
    let name = st["panes"][pi]["agent"].t("name");
    let role = role_of(&name);
    let step = {
        if !script.at(role).is_array() { script[role] = json!([]); }
        let q = script[role].as_array_mut().unwrap();
        if q.is_empty() { default_step(role) } else { q.remove(0) }
    };
    st["panes"][pi]["agent"]["prompts"].as_array_mut().map(|a| a.push(json!(prompt)));
    bump(st, pi, "working");
    run(st, pi, prompt, step);
}

/// The rest of the turn of the agent in pane `pi` (its step's `then`), now.
/// One look at the agent in pane `pi` (the board reading it): its `then` plays once its `thenIn` looks are spent (0: never).
pub fn look(st: &mut Value, pi: usize) {
    let n = st["panes"][pi]["agent"].i("thenIn");
    if n <= 0 || !st["panes"][pi]["agent"].at("then").is_object() { return; }
    st["panes"][pi]["agent"]["thenIn"] = json!(n - 1);
    if n - 1 == 0 { go_on(st, pi); }
}

pub fn go_on(st: &mut Value, pi: usize) {
    let (step, prompt) = { let a = &mut st["panes"][pi]["agent"]; (a["then"].take(), a.arr("prompts").last().map(text).unwrap_or_default()) };
    if step.is_object() { run(st, pi, &prompt, step); }
}

fn run(st: &mut Value, pi: usize, prompt: &str, step: Value) {
    let (name, cwd) = (st["panes"][pi]["agent"].t("name"), st["panes"][pi].t("cwd"));
    let dir = Path::new(&cwd).to_path_buf();
    let first = st["panes"][pi]["agent"].arr("prompts").first().map(text).unwrap_or_default();
    let mine = told(&first);
    if role_of(&name) != "coordinator" {
        if step.b("merge") { let _ = git(&dir, &["merge", "-q", "--no-edit", step.s("merge")]); }
        for (rel, body) in step.at("files").as_object().cloned().unwrap_or_default() { write(&dir.join(&rel), &text(&body)); }
        if step.b("commit") { let _ = git(&dir, &["add", "-A"]); let _ = git(&dir, &["-c", "user.email=agent@test", "-c", "user.name=agent", "commit", "-qm", step.s("commit")]); }
        for c in step.arr("git") {
            let a: Vec<String> = c.as_array().map(|a| a.iter().map(text).collect()).unwrap_or_default();
            let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
            if let Err(e) = git(&dir, &a) { panic!("git {a:?}: {e}"); }
        }
        if step.at("note").is_string() {
            let file = match &mine { Some(m) if !step.b("oldNote") => m.join("closing-note.md"), _ => dir.join(".tern-wingman").join("closing-note.md") };
            write(&file, &step.s("note"));
        }
        if let (true, Some(m)) = (step.b("plan"), &mine) { write(&m.join("artifacts").join("plan").join("plan.md"), step.s("plan")); }
        if !step.at("comparison").is_null() {
            let id = regex::Regex::new(r"^Work board task (\S+),").unwrap().captures(prompt).map(|c| c[1].to_string()).unwrap_or_else(|| "x/0".into());
            let c = step.at("comparison");
            write(&task_dir(&id).join("compare").join("comparison.json"), &if c.is_string() { text(c) } else { c.to_string() });
        }
        if let (true, Some(_)) = (step.b("report"), told(&first)) {
            let id = regex::Regex::new(r"^Work board task (\S+),").unwrap().captures(&first).map(|c| c[1].to_string()).unwrap_or_default();
            let mut p = tw_flow::store::files::reports_dir();
            for part in id.split('/') { p.push(part); }
            write(&p.join("report.md"), &step.s("report"));
        }
        if step.at("verdict").is_object() {
            if let Some(m) = &mine {
                for (n, body) in step.at("evidence").as_object().cloned().unwrap_or_default() { write(&m.join("review").join(n), &text(&body)); }
                let mut v = step.at("verdict").clone();
                if !v.b("commit") || v.s("commit") == "HEAD" { v["commit"] = json!(git(&dir, &["rev-parse", "HEAD"]).unwrap_or_default()); }
                write(&m.join("review").join("verdict.json"), &v.to_string());
            }
        }
    }
    if step.b("helper") { super::endings::helper_ends(st, pi, step.s("helper") == "running"); }
    if step.b("ends") || step.b("hook") { super::endings::end_turn(st, pi, prompt, &step); }
    if step.b("session") { st["panes"][pi]["agent"]["session"] = step.at("session").clone(); }
    if step.b("screen") { st["panes"][pi]["agent"]["screen"] = step.at("screen").clone(); }
    if step.at("then").is_object() { let a = &mut st["panes"][pi]["agent"]; a["then"] = step.at("then").clone(); a["thenIn"] = json!(if step.at("after").is_number() { step.i("after") } else { 3 }); }
    if step.b("exit") { st["panes"][pi]["agent"] = Value::Null; return; }
    if step.b("closed") { st["panes"].as_array_mut().unwrap().remove(pi); return; }
    let status = if step.b("status") { step.t("status") } else { "done".into() };
    if status != "working" { bump(st, pi, &status); }
}
/// The agent in pane `pi` moves to `status`, as the Tern plugin reports it: a new state-change seq, and a completion
/// seq when the turn ended (done or idle), which the board reads as the turn's end.
pub fn bump(st: &mut Value, pi: usize, status: &str) {
    let seq = st.i("seq") + 1; st["seq"] = json!(seq);
    let a = &mut st["panes"][pi]["agent"];
    a["status"] = json!(status); a["seq"] = json!(seq);
    if status == "done" || status == "idle" { a["completion"] = json!(seq); }
}
