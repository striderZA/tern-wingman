//! The fake Tern plugin's view of a pane (`pane.inspect`) and its launch (`agent.start`): the knobs tests use to
//! model a pane that still hosts a program, a launch that never produces an agent, one that quits as it starts, a
//! launch that only becomes ready after a few looks, one whose omp reports no model selected, and one whose omp is
//! slow to report its model and session file.
use serde_json::{json, Value};
use tw_core::json::*;
use tw_core::tern::cli::{err, TernRes};

fn is_reviewer(name: &str) -> bool {
    let mut it = name.rsplit('-');
    let last = it.next().unwrap_or("");
    last == "r" || (last.len() == 4 && last.chars().all(|c| c.is_ascii_digit()) && it.next() == Some("r"))
}
fn take_count(st: &mut Value, key: &str) -> bool {
    let n = st.i(key);
    if n > 0 { st[key] = json!(n - 1); true } else { false }
}
fn pane_index(st: &Value, id: &str) -> Option<usize> { st.arr("panes").iter().position(|p| p.s("pane_id") == id) }

/// What the window reports of the fake pane: listed (unless `unlisted` or abandoned), its program/kind/busy/at_prompt,
/// and an agent row for the pane's agent unless `readyAfter` looks are still to pass. `startupLooks`: this many looks
/// before a new omp reports its model and session file; `noModel`: it reports omp's `no-model` placeholder instead.
pub fn pane_probe(st: &mut Value, i: usize) -> Value {
    let no_file = st.b("noSessionFile");
    let no_model = st.b("noModel");
    let p = &mut st["panes"][i];
    let listed = !p.b("unlisted") && !p.b("detached") && !p.b("abandoned");
    let exited = p.at("exited").is_object();
    let occupied = p.at("occupied").clone();
    let mut agents = vec![];
    if p.at("agent").is_object() {
        let ready_after = p["agent"].i("readyAfter");
        if ready_after > 0 {
            p["agent"]["readyAfter"] = json!(ready_after - 1);
        } else {
            let pending = {
                let n = p["agent"].i("startup");
                if n > 0 { p["agent"]["startup"] = json!(n - 1); true } else { false }
            };
            let a = p.at("agent");
            let args: Vec<String> = a.arr("args").iter().map(text).collect();
            let program = tw_flow::agents::kinds::program(&a.t("kind")).to_string();
            let command = if args.is_empty() { program } else { format!("{program} {}", args.join(" ")) };
            let session = args.windows(2).find(|w| w[0] == "--resume" || w[0] == "--session-id").map(|w| w[1].clone()).unwrap_or_default();
            let file = if pending || no_file { String::new() } else if let Some(f) = a.at("sessionFile").as_str() { f.to_string() } else if !session.is_empty() { format!("C:/omp/sessions/_{session}.jsonl") } else { String::new() };
            let model = if pending { String::new() } else if no_model { "no-model".into() } else if let Some(m) = a.at("model").as_str() { m.to_string() } else { "test-model".into() };
            agents.push(json!({ "pane": p.s("pane_id"), "command": command, "model": model, "state": a.s("status"), "omp_session_file": file }));
        }
    }
    let program = if let Some(w) = occupied.as_str() { w.to_string() } else if let Some(w) = p.at("program").as_str() { w.to_string() } else if p.at("agent").is_object() || occupied.is_object() { "omp".into() } else if exited { String::new() } else { "pwsh".into() };
    let kind = if let Some(k) = p.at("kind").as_str() { k.to_string() } else if p.at("agent").is_object() || occupied.as_str().is_some() { "agent".into() } else { "terminal".into() };
    let busy = if let Some(b) = p.at("busy").as_bool() { b } else { occupied.as_str().is_some() || occupied.is_object() || p.at("agent").is_object() && p.at("agent").s("status") == "working" };
    let at_prompt = if let Some(b) = p.at("atPrompt").as_bool() { b } else { occupied.is_null() && !p.at("agent").is_object() && !exited && !p.b("unlisted") };
    json!({ "listed": listed, "real": p.at("real").as_str().unwrap_or(p.s("pane_id")), "kind": kind, "program": program, "busy": busy, "at_prompt": at_prompt, "exited": exited, "agents": agents })
}

/// `agent.start`: refuses with `refuse_start`, produces no agent with `neverReady`/`neverReadyReviewer`, exits with status
/// 1 at once with `quitOnStart`/`quitOnStartReviewer`, delays its agent row by `readyAfter` looks, or starts it blocking
/// on `dialogs`. Returns the agent object as the board reads it.
pub fn start(st: &mut Value, req: &Value) -> TernRes<Value> {
    if st.b("refuse_start") { return Err(err("agent_start_failed", "the program could not be started in this pane")); }
    let pid = req.s("pane_id");
    let Some(i) = pane_index(st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
    st["panes"][i]["abandoned"] = Value::Null; // a new launch opens a usable pane again
    let name = req.s("name");
    let reviewer = is_reviewer(&name);
    let review_key = if reviewer { "neverReadyReviewer" } else { "neverReady" };
    if take_count(st, review_key) {
        st["panes"][i]["agent"] = Value::Null;
        st["panes"][i]["exited"] = Value::Null; // the launch cleared the earlier exit and produced no agent
        return Ok(json!({ "agent": Value::Null }));
    }
    let quit_key = if reviewer { "quitOnStartReviewer" } else { "quitOnStart" };
    if take_count(st, quit_key) {
        st["panes"][i]["agent"] = Value::Null;
        st["panes"][i]["exited"] = json!({ "status": 1, "at": tw_flow::clock::now() });
        return Ok(json!({ "agent": Value::Null }));
    }
    let np = st.i("nextP"); st["nextP"] = json!(np + 1);
    let delay = st.i("readyAfter");
    if delay > 0 { st["readyAfter"] = json!(delay - 1); }
    // `slowStart`: the program takes that many prompts' looks before it is up (its box keeps what it is typed).
    st["panes"][i]["agent"] = json!({ "kind": req.s("kind"), "name": name, "status": "idle", "pid": np, "prompts": [], "args": req.at("args").clone(), "boot": st.i("slowStart"), "readyAfter": delay, "startup": st.i("startupLooks") });
    st["panes"][i]["exited"] = Value::Null;
    if st.at("startScreen").is_string() { st["panes"][i]["screen"] = st.at("startScreen").clone(); }
    // `dialogs`: a kind's startup dialog waits for an answer: the start is refused and the agent is blocked, as
    // v1.0.0's fake had it, until a key is pressed in it (agent.keys: enter answers a blocked agent).
    let kind = req.s("kind");
    let d = st.at("dialogs").i(&kind);
    if d > 0 {
        st["dialogs"][&kind] = json!(d - 1);
        st["panes"][i]["agent"]["status"] = json!("blocked");
        return Err(err("agent_not_ready", format!("agent {} is blocked during startup and is not ready for prompts", req.s("name"))));
    }
    Ok(json!({ "agent": super::peer::agent_out(&st.arr("panes")[i]) }))
}
