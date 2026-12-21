//! What Tern Wingman owns in Tern: the workspaces (a task's group of tabs, kept here: Tern has no such thing) and the
//! panes it opened. Every op that names a pane or a workspace is checked against this record, so a pane of yours (a
//! shell, another agent) is never listed, written to, focused or closed by the board. A pane has a stable id of the
//! board's own (`tp3`), which is what tasks keep; the plugin's pane number is bound to it once the tab is really open
//! (`real`), and bound again when Tern restores the pane after a restart (`relink`). A pane not opened yet is `pending`:
//! the tab opens with the agent's launch (`agent.start`), so the program starts inside it with the task's environment.
//! The record is one file in the data folder, written under the lock of the one `serve` of this home.
use crate::json::*;
use crate::store::files::{data_dir, read_json, write_json};
use std::path::PathBuf;

pub struct Reg { pub v: Value }
fn file() -> PathBuf { data_dir().join("tern-panes.json") }

impl Reg {
    pub fn load() -> Reg {
        let mut v = read_json(&file()).filter(|v| v.is_object()).unwrap_or_else(|| json!({}));
        for k in ["workspaces", "panes"] { if !v.at(k).is_object() { v[k] = json!({}); } }
        if !v.at("next").is_u64() { v["next"] = json!(1); }
        Reg { v }
    }
    pub fn save(&self) { let _ = write_json(&file(), &self.v); }
    fn take_n(&mut self) -> u64 { let n = self.v.at("next").as_u64().unwrap_or(1); self.v["next"] = json!(n + 1); n }
    pub fn new_workspace(&mut self, cwd: &str, label: &str) -> String {
        let id = format!("tw{}", self.take_n());
        self.v["workspaces"][&id] = json!({ "workspace_id": id, "cwd": cwd, "label": label });
        id
    }
    pub fn workspace(&self, id: &str) -> Option<&Value> { self.v.at("workspaces").get(id) }
    pub fn workspaces(&self) -> Vec<Value> { self.v.at("workspaces").as_object().map(|o| o.values().cloned().collect()).unwrap_or_default() }
    pub fn drop_workspace(&mut self, id: &str) { if let Some(o) = self.v["workspaces"].as_object_mut() { o.remove(id); } }
    /// A pane of the workspace, not open yet: its tab opens when its agent starts.
    pub fn new_pane(&mut self, ws: &str, cwd: &str, label: &str, env: &Value) -> String {
        let id = format!("tp{}", self.take_n());
        self.v["panes"][&id] = json!({ "pane_id": id, "tab_id": id, "workspace_id": ws, "cwd": cwd, "label": label, "env": env, "real": Value::Null, "agent": Value::Null });
        id
    }
    pub fn pane(&self, id: &str) -> Option<&Value> { self.v.at("panes").get(id) }
    pub fn pane_mut(&mut self, id: &str) -> Option<&mut Value> { self.v["panes"].get_mut(id) }
    pub fn panes(&self) -> Vec<Value> { self.v.at("panes").as_object().map(|o| o.values().cloned().collect()).unwrap_or_default() }
    pub fn drop_pane(&mut self, id: &str) { if let Some(o) = self.v["panes"].as_object_mut() { o.remove(id); } }
    /// The board's pane the plugin's pane number is bound to.
    pub fn by_real(&self, real: &str) -> Option<String> { self.panes().iter().find(|p| p.s("real") == real).map(|p| p.t("pane_id")) }
    pub fn bind(&mut self, id: &str, real: &str) {
        // One plugin pane is one board pane: a number moved to another pane is taken off the first.
        for other in self.panes().iter().filter(|p| p.s("real") == real && p.s("pane_id") != id) { if let Some(p) = self.pane_mut(other.s("pane_id")) { p["real"] = Value::Null; } }
        if let Some(p) = self.pane_mut(id) { p["real"] = json!(real); }
    }
}
