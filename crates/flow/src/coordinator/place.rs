//! Where a coordinator lives on Tern: a tab of its own, labelled after it (`Coordinator`, `<repo> coordinator`), opened with
//! the agent's launch (core/tern/ops.rs: the tab opens when `agent.start` runs). Tern has no workspaces, so each
//! coordinator has one of the board's own (a record that groups its tab) labelled after it: that is how a tab whose state
//! was lost is found again. The tab is the pane's own program (`omp … --session-id`), so Tern restores it after a restart
//! and runs the same conversation again (tern/launch.rs).
use super::co::Co;
use super::state::{change, get, home};
use crate::err::Res;
use crate::json::*;
use crate::tern::Tern;

pub const COORDINATOR_TAB: &str = "Coordinator";
/// Forgets where it is: its tab is gone (closed, or never opened).
pub fn nowhere(c: &mut Obj) { for k in ["workspace", "space", "tab", "pane", "terminal", "agent", "paneWas"] { c.put(k, Value::Null); } }
/// Not written down (the state file was lost) but there: the board's own record of a tab labelled after it.
fn adopt(api: &Tern, co: &Co) -> Option<Value> {
    let ws = api.workspaces().ok()?.into_iter().find(|w| w.s("label") == co.name())?;
    api.panes(Some(ws.s("workspace_id"))).ok()?.into_iter().next()
}
/// Its tab, found or made: one pane, in its own folder, not running its program yet. Returns the pane.
pub fn open_tab(api: &Tern, co: &Co, env: &[(String, String)]) -> Res<Value> {
    let pane = match adopt(api, co) {
        Some(p) => p,
        None => {
            let r = api.workspace_create(&home(co).display().to_string(), &co.name(), env)?;
            if !r.at("root_pane").is_object() { crate::fail!("Tern opened no terminal for the {}", co.name()); }
            let mut p = r.at("root_pane").clone();
            if p.at("workspace_id").is_null() { p["workspace_id"] = r.at("workspace").at("workspace_id").clone(); }
            p
        }
    };
    change(co, |c| {
        c.put("socket", co.socket.as_str()); c.put("workspace", Value::Null); c.put("space", pane.at("workspace_id").clone());
        c.put("tab", pane.at("tab_id").clone()); c.put("pane", pane.at("pane_id").clone()); c.put("terminal", Value::Null); c.put("paneWas", Value::Null);
        if !c.b("run") && pane.b("agent") { c.put("run", json!({ "kind": pane.at("agent") })); } // found running
        true
    })?;
    Ok(pane)
}
/// Close it: its tab and the record around it.
pub fn close_place(api: &Tern, c: &Obj) {
    if c.b("space") { let _ = api.workspace_close(c.s("space")); }
    if c.b("pane") { let _ = api.pane_close(c.s("pane")); }
}
/// Whether a state still names a place that exists.
pub fn there(api: &Tern, co: &Co) -> Option<Value> { get(co).filter(|c| c.b("pane")).and_then(|c| api.pane_get(c.s("pane"))) }
