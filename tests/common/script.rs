//! The scripted agent: what an agent in a pane does with a prompt, as v1.0.0's fake agents did. Each prompt plays the next
//! step of the script for its role (worker; reviewer for a name ending in -r; picker for -pick; the coordinator): it
//! writes files, commits, writes the closing note, the plan, the comparison, the report or the verdict where the board
//! tells an agent to, and sets its status. A step's `then` is the rest of the same turn, played by `go_on`. Not ported
//! from v1.0.0: the recorded turn endings (tests/fixtures/endings). A step's `ends` is the turn's end written into the
//! agent's session file in omp's shape (an assistant entry with `stopReason`: error with `errorMessage`/`errorStatus`,
//! aborted, length, or stop with `text`), after the prompt that started the turn; `hook: true` also calls the board's
//! turn-end hook back, as omp's hook does, under the launch's token.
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
/// The closing-note path the board names in a prompt (`… to <path>/closing-note.md (the board's own folder …`), if any.
/// A resumed session carries no task header, so its latest prompt is the only place the folder is named.
fn note_path(prompt: &str) -> Option<PathBuf> {
    regex::Regex::new(r"([^\s()]*closing-note\.md)").unwrap().captures(prompt).map(|c| PathBuf::from(&c[1]))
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

/// One scripted turn for the agent in pane `pn`, answering `prompt`. `st` is the Tern world; `script` the turns by role.
pub fn play(st: &mut Value, script: &mut Value, pn: usize, prompt: &str) {
    let name = st["panes"][pn]["agent"].t("name");
    let role = role_of(&name);
    let step = {
        if !script.at(role).is_array() { script[role] = json!([]); }
        let q = script[role].as_array_mut().unwrap();
        if q.is_empty() { default_step(role) } else { q.remove(0) }
    };
    st["panes"][pn]["agent"]["prompts"].as_array_mut().map(|a| a.push(json!(prompt)));
    bump(st, pn, "working");
    run(st, pn, prompt, step);
}

/// The rest of the turn of the agent in pane `pn` (its step's `then`), now.
/// One look at the agent in pane `pn` (the board reading it): its `then` plays once its `thenIn` looks are spent (0: never).
pub fn look(st: &mut Value, pn: usize) {
    let n = st["panes"][pn]["agent"].i("thenIn");
    if n <= 0 || !st["panes"][pn]["agent"].at("then").is_object() { return; }
    st["panes"][pn]["agent"]["thenIn"] = json!(n - 1);
    if n - 1 == 0 { go_on(st, pn); }
}

pub fn go_on(st: &mut Value, pn: usize) {
    let (step, prompt) = { let a = &mut st["panes"][pn]["agent"]; (a["then"].take(), a.arr("prompts").last().map(text).unwrap_or_default()) };
    if step.is_object() { run(st, pn, &prompt, step); }
}

fn run(st: &mut Value, pn: usize, prompt: &str, step: Value) {
    let (name, cwd) = (st["panes"][pn]["agent"].t("name"), st["panes"][pn].t("cwd"));
    let dir = Path::new(&cwd).to_path_buf();
    let first = st["panes"][pn]["agent"].arr("prompts").first().map(text).unwrap_or_default();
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
            let latest = st["panes"][pn]["agent"].arr("prompts").last().map(text).unwrap_or_default();
            let file = match (note_path(&latest), &mine) {
                _ if step.b("oldNote") => dir.join(".tern-wingman").join("closing-note.md"),
                (Some(p), _) => p,
                (None, Some(m)) => m.join("closing-note.md"),
                (None, None) => dir.join(".tern-wingman").join("closing-note.md"),
            };
            write(&file, &step.s("note"));
            // A coarse file clock can stamp the note a few ms before the arming that preceded it (flow/task.rs
            // FILE_CLOCK_LAG_MS): with `noteFileTimeBeforeArm` the note's file time is set 2 ms before its turn's armedAt.
            if step.b("noteFileTimeBeforeArm") {
                if let Some(id) = regex::Regex::new(r"^Work board task (\S+),").unwrap().captures(&first).map(|c| c[1].to_string()) {
                    if let Some(t) = tw_flow::store::tasks::get(&id) {
                        let armed = t.f("armedAt");
                        std::fs::OpenOptions::new().write(true).open(&file).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs_f64((armed - 2.0) / 1000.0)).unwrap();
                    }
                }
            }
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
    if role_of(&name) == "coordinator" { talk_write(st, pn, prompt, &step); }
    else if step.at("ends").is_object() { ends_write(st, pn, &first, prompt, &role_of(&name), &step); }
    // `saves`: a program that saves its conversation (omp) has a session file once it has taken a prompt.
    else if st.b("saves") { if let Some((file, _)) = session_of(st, pn) { session_write(&file, prompt, None, None); } }
    if step.b("session") { st["panes"][pn]["agent"]["session"] = step.at("session").clone(); }
    if step.b("screen") { st["panes"][pn]["agent"]["screen"] = step.at("screen").clone(); }
    if step.at("then").is_object() { let a = &mut st["panes"][pn]["agent"]; a["then"] = step.at("then").clone(); a["thenIn"] = json!(if step.at("after").is_number() { step.i("after") } else { 3 }); }
    // `exit: 2` also records the pane exit (status and time), as Tern reports a killed program; `exit: true` leaves it unset.
    if let Some(status) = step.at("exit").as_i64() { st["panes"][pn]["exited"] = json!({ "status": status, "at": tw_flow::clock::now() }); }
    if step.b("exit") || step.at("exit").is_i64() { st["panes"][pn]["agent"] = Value::Null; return; }
    if step.b("closed") { st["panes"].as_array_mut().unwrap().remove(pn); return; }
    let status = if step.b("status") { step.t("status") } else { "done".into() };
    if status != "working" { bump(st, pn, &status); }
}
/// The agent in pane `pn` moves to `status`, as the Tern plugin reports it: a new state-change seq, and a completion
/// seq when the turn ended (done or idle), which the board reads as the turn's end.
pub fn bump(st: &mut Value, pn: usize, status: &str) {
    let seq = st.i("seq") + 1; st["seq"] = json!(seq);
    let a = &mut st["panes"][pn]["agent"];
    a["status"] = json!(status); a["seq"] = json!(seq);
    if status == "done" || status == "idle" { a["completion"] = json!(seq); }
}

/// The agent's session file for the pane `pn`: `<agent dir>/sessions/<folder>/<time>_<id>.jsonl`, with the id its launch
/// named (`--session-id` or `--resume`), and that id.
fn session_of(st: &Value, pn: usize) -> Option<(PathBuf, String)> {
    let args: Vec<String> = st["panes"][pn]["agent"].arr("args").iter().map(text).collect();
    let id = args.windows(2).find(|w| w[0] == "--session-id" || w[0] == "--resume").map(|w| w[1].clone())?;
    let cwd = Path::new(&st["panes"][pn].t("cwd")).to_path_buf();
    let root = tw_flow::agents::skills::omp::agent_dir(&tw_flow::store::files::user_home(), &cwd).join("sessions");
    let want = format!("_{id}.jsonl");
    let file = tw_flow::agents::read_turn::find_file(&root, &|n| n.ends_with(&want), 1).into_iter().next().unwrap_or_else(|| root.join("folder").join(format!("2026-01-01T00-00-00-000Z{want}")));
    Some((file, id))
}
/// What omp saves of a turn, as `message` lines of its session file: the prompt it took (a user entry), then its end, if
/// any: `said` as a `stop`, or `ends` as it is (an assistant entry whose `stopReason` is error, aborted or length, with
/// its `errorMessage` and `errorStatus`; its `text` is the entry's words).
fn session_write(file: &Path, prompt: &str, said: Option<&str>, ends: Option<&Value>) {
    use std::io::Write;
    if let Some(d) = file.parent() { let _ = std::fs::create_dir_all(d); }
    let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) else { return };
    let at = tw_flow::clock::now();
    let n = std::fs::metadata(file).map(|m| m.len()).unwrap_or(0);
    let _ = writeln!(f, "{}", json!({ "type": "message", "id": format!("u{n}"), "timestamp": at, "message": { "role": "user", "content": [{ "type": "text", "text": prompt }] } }));
    let end = match (said, ends) {
        (_, Some(e)) => {
            let mut m = json!({ "role": "assistant", "content": [{ "type": "text", "text": e.t("text") }] });
            for (k, v) in e.as_object().cloned().unwrap_or_default() { if k != "text" { m[k] = v; } }
            m
        }
        (Some(s), None) => json!({ "role": "assistant", "content": [{ "type": "text", "text": s }], "stopReason": "stop" }),
        (None, None) => return,
    };
    // A turn ends after the prompt that starts it was taken: an ended turn is stamped a second on, so that the board,
    // which reads "a turn after the one it sent", sees this one as the turn its prompt began (the clock is ms-coarse).
    let end_at = at + if ends.is_some() { 1000 } else { 1 };
    let _ = writeln!(f, "{}", json!({ "type": "message", "id": format!("a{n}"), "timestamp": end_at, "message": end }));
}
/// What the coordinator's program saves of a turn: the prompt it took and (`said`) what it answered.
fn talk_write(st: &Value, pn: usize, prompt: &str, step: &Value) {
    let Some((file, _)) = session_of(st, pn) else { return };
    session_write(&file, prompt, step.b("said").then(|| step.s("said")), None);
}
/// A worker's or reviewer's turn that ends in its session file as the step says (`ends`), and, with `hook`, the
/// turn-end hook the board installed in the agent calls back as it does (omp's hook: the session and the file it is in).
fn ends_write(st: &Value, pn: usize, first: &str, prompt: &str, role: &str, step: &Value) {
    let Some((file, session)) = session_of(st, pn) else { return };
    session_write(&file, prompt, None, Some(step.at("ends")));
    if !step.b("hook") { return; }
    let Some(id) = regex::Regex::new(r"^Work board task (\S+),").unwrap().captures(first).map(|c| c[1].to_string()) else { return };
    let tokens: Value = std::fs::read_to_string(task_dir(&id).join("tokens.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
    let (role, token, round) = if role == "reviewer" {
        let round = tokens.at("reviewer").as_object().and_then(|o| o.keys().filter_map(|k| k.parse::<i64>().ok()).max()).unwrap_or(0);
        ("reviewer", tokens.at("reviewer").t(&round.to_string()), round)
    } else { ("agent", tokens.t("agent"), 0) };
    tw_flow::turn::turn_ended(&id, role, &token, round, &[json!({ "session_id": session, "transcript_path": file.display().to_string() }).to_string()]);
}
