//! The fake Tern plugin's processes: the agents' helpers and the commands run in panes, as the tests set them up (flags on
//! a pane: `helper` (an MCP server wired to its agent), `tool` (a dev server left running), `child` (a command that is
//! not wired), `wrapped`, `busy`). Agent 1 runs with one process under it: 2 (wired to it), or 3, which is not.
//! Killing a process is recorded; `alive` says whether a process still runs (2, 3 and 6, until killed).
use serde_json::{json, Value};
use tw_flow::json::*;
use tw_core::tern::procs::Wiring;

fn has(st: &Value, k: &str) -> bool { st.arr("panes").iter().any(|p| p.b(k)) }

/// The processes started by process `pid`.
pub fn kids(st: &Value, pid: i64) -> Vec<i64> {
    let panes = st.arr("panes");
    let helper_lsp = panes.iter().any(|p| p.s("helper") == "lsp");
    let helper_own = panes.iter().any(|p| p.s("helper") == "own");
    if pid == 2 && helper_lsp { vec![4] }
    else if pid == 1 && helper_own { vec![5] }
    else if pid != 1 { vec![] }
    else if has(st, "tool") { vec![6] }
    else if has(st, "child") || has(st, "wrapped") { vec![3] }
    else { vec![2] }
}
/// Whether a process beside an agent is wired to it (2 and 5), or else what its streams are wired to (`child`).
pub fn wiring(st: &Value, pid: i64) -> Wiring {
    if (pid == 2 && !has(st, "tool")) || pid == 5 { return Wiring::Agent; }
    Wiring::Terminal
}
/// The command a process runs (its command line, as a process table shows it).
pub fn command(st: &Value, pid: i64) -> Option<String> {
    match pid {
        6 if has(st, "tool") => Some("node /srv/app/dev-server.js --port 3000".into()),
        2 => Some("node /opt/mcp/server.js --stdio".into()),
        3 => Some("sleep 600".into()),
        4 => Some("gopls telemetry".into()),
        5 => Some("gopls".into()),
        _ => None,
    }
}
pub fn alive(st: &Value, pid: i64) -> Option<bool> { [2, 3, 6].contains(&pid).then(|| !st.arr("killed").contains(&json!(pid))) }
/// Ends process `pid`: recorded as killed, and the agent it ran is gone from its pane.
pub fn kill(st: &mut Value, pid: i64) {
    st["killed"].as_array_mut().map(|a| a.push(json!(pid)));
    if st["killed"].is_null() { st["killed"] = json!([pid]); }
    for p in st["panes"].as_array_mut().into_iter().flatten() { if p.at("agent").i("pid") == pid { p["agent"] = Value::Null; } }
}
