//! The tabs the board opens beside a task's session on Tern: a reviewer's and the picker's. A reviewer's tab is closed
//! when its review ends (its pane too, for a task from before reviewers had tabs). Labels: names.rs.
use crate::err::Res;
use crate::json::*;
use crate::tern::Tern;

/// A tab's ids: { tab, pane, terminal }.
pub struct Opened { pub tab: String, pub pane: String, pub terminal: String }

/// Opens a tab in the task's session, labelled `label`, and returns its root pane. `who` names what the tab is for.
pub fn open_tab(api: &Tern, t: &Obj, label: &str, cwd: &str, env: &[(String, String)], who: &str) -> Res<Opened> {
    let ws = t.at("link").s("workspace");
    let made = api.tab_create(ws, cwd, label, env)?;
    let tab = made.at("tab").s("tab_id").to_string();
    let pane = if made.at("root_pane").is_object() { made.at("root_pane").clone() } else { api.panes(Some(ws))?.into_iter().find(|p| p.s("tab_id") == tab).unwrap_or(Value::Null) };
    if pane.is_null() { crate::fail!("Tern opened no terminal for {who}"); }
    Ok(Opened { tab, pane: pane.t("pane_id"), terminal: pane.t("terminal_id") })
}
pub fn open_reviewer_tab(api: &Tern, t: &Obj, round: i64, by: &str, cwd: &str, env: &[(String, String)], label: Option<&str>) -> Res<Opened> {
    let l = label.map(String::from).unwrap_or_else(|| crate::names::reviewer_tab(round, by));
    open_tab(api, t, &l, cwd, env, "the reviewer")
}
/// `reviewer`: what the task keeps of it (link.reviewer). One from before reviewers had tabs has only a pane.
pub fn close_reviewer_tab(api: &Tern, reviewer: &Value) {
    if !reviewer.is_object() { return; }
    if reviewer.b("tab") { api.tab_close(reviewer.s("tab")); }
    if reviewer.b("pane") { api.pane_close(reviewer.s("pane")); }
}
