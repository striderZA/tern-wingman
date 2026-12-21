//! A stand-in for the Tern plugin, for tests: no plugin, no terminals, no model calls. Its world is one JSON record
//! (workspaces, tabs, panes, the agents on them, what was typed), answered for in the test's own thread
//! (tern::cli::set_fake), so a test's calls start no program. Operations answer as the plugin does (api.rs reads
//! `workspaces`, `workspace`, `tab`, `root_pane`, `panes`, `pane`, `agents`, `agent`, `text`, `shell_pid`, `children`);
//! an op the model does not know fails with `unknown_op`.
use tw_flow::json::{json, Value};
use std::cell::RefCell;
use tw_core::json::*;
use super::{procs, script};
use tw_core::tern::cli::{err, Peer, TernRes};
use tw_core::tern::procs::Wiring;

pub struct FakePeer { pub st: RefCell<Value>, pub script: RefCell<Value> }

impl Default for FakePeer { fn default() -> Self { FakePeer { st: RefCell::new(json!({ "nextW": 1, "nextP": 100, "workspaces": [], "tabs": [], "panes": [], "calls": [] })), script: RefCell::new(json!({})) } } }

fn arr<'a>(v: &'a mut Value, k: &str) -> &'a mut Vec<Value> { if !v.at(k).is_array() { v[k] = json!([]); } v[k].as_array_mut().unwrap() }
fn ws_out(w: &Value) -> Value { let mut o = json!({ "workspace_id": w.at("workspace_id"), "label": w.at("label"), "cwd": w.at("cwd") }); if w.at("worktree").is_object() { o["worktree"] = w.at("worktree").clone(); } o }
fn tab_out(t: &Value) -> Value { json!({ "tab_id": t.at("tab_id"), "workspace_id": t.at("workspace_id"), "label": t.at("label") }) }
fn pane_out(p: &Value) -> Value { json!({ "pane_id": p.at("pane_id"), "workspace_id": p.at("workspace_id"), "tab_id": p.at("tab_id"), "cwd": p.at("cwd"), "agent": p.at("agent").at("kind") }) }
fn agent_out(p: &Value) -> Value {
    let a = p.at("agent");
    let mut o = json!({ "agent": a.at("kind"), "agent_status": a.at("status"), "name": a.at("name"), "pane_id": p.at("pane_id"), "workspace_id": p.at("workspace_id"), "tab_id": p.at("tab_id"), "cwd": p.at("cwd"), "state_change_seq": a.at("seq") });
    // As the plugin gives it: no completion seq while a turn is going, only once it has ended.
    if !a.at("completion").is_null() && a.s("status") != "working" { o["completion_seq"] = a.at("completion").clone(); }
    o
}

impl FakePeer {
    /// A workspace with its one tab and its root pane, as the plugin makes them.
    pub fn make_workspace(st: &mut Value, cwd: &str, label: &str, worktree: Value) -> (Value, Value, Value) {
        let n = st.i("nextW"); st["nextW"] = json!(n + 1);
        let wid = format!("w{n}");
        let tid = format!("{wid}:t1");
        let np = st.i("nextP"); st["nextP"] = json!(np + 1);
        let pid = format!("{wid}:p1");
        let mut w = json!({ "workspace_id": wid, "label": label, "cwd": cwd });
        if worktree.is_object() { w["worktree"] = worktree; }
        let t = json!({ "tab_id": tid, "workspace_id": wid, "label": "1" });
        let p = json!({ "pane_id": pid, "workspace_id": wid, "tab_id": tid, "cwd": cwd, "agent": Value::Null, "typed": [] });
        arr(st, "workspaces").push(w.clone());
        arr(st, "tabs").push(t.clone());
        arr(st, "panes").push(p.clone());
        (w, t, p)
    }
    fn pane_index(st: &Value, id: &str) -> Option<usize> { st.arr("panes").iter().position(|p| p.s("pane_id") == id) }
    fn tab_index(st: &Value, id: &str) -> Option<usize> { st.arr("tabs").iter().position(|t| t.s("tab_id") == id) }
    /// A pane on the tab's workspace, after its last sibling.
    fn add_pane(st: &mut Value, tab: &str, cwd: &str) -> Value {
        let ws = st.arr("tabs").iter().find(|t| t.s("tab_id") == tab).map(|t| t.s("workspace_id").to_string()).unwrap_or_default();
        let np = st.i("nextP"); st["nextP"] = json!(np + 1);
        let p = json!({ "pane_id": format!("{ws}:p{np}"), "workspace_id": ws, "tab_id": tab, "cwd": cwd, "agent": Value::Null, "typed": [] });
        arr(st, "panes").push(p.clone());
        p
    }
    /// Drops what a closed tab or workspace held.
    fn drop_tab(st: &mut Value, tab: &str) {
        arr(st, "panes").retain(|p| p.s("tab_id") != tab);
        arr(st, "tabs").retain(|t| t.s("tab_id") != tab);
    }
}

impl Peer for FakePeer {
    fn answer(&self, op: &str, args: &[String], input: &str) -> TernRes<Value> {
        let _ = args;
        let mut st = self.st.borrow_mut();
        let req: Value = serde_json::from_str(input).unwrap_or(json!({}));
        // What the board asked, one line each: an agent start as its command line (`agent start <name> --kind <kind> …`).
        let line = if op == "agent.start" { format!("agent start {} --kind {} --pane {}", req.s("name"), req.s("kind"), req.s("pane_id")) } else { op.to_string() };
        arr(&mut st, "calls").push(json!(line));
        let wid = req.s("workspace_id").to_string();
        let tid = req.s("tab_id").to_string();
        let pid = req.s("pane_id").to_string();
        match op {
            "session.list" => Ok(json!({ "sessions": ["default"] })),
            "workspace.list" => Ok(json!({ "workspaces": st.arr("workspaces").iter().map(ws_out).collect::<Vec<_>>() })),
            "workspace.get" => match st.arr("workspaces").iter().find(|w| w.s("workspace_id") == wid).map(ws_out) {
                Some(w) => Ok(json!({ "workspace": w })),
                None => Err(err("workspace_not_found", format!("workspace {wid} not found"))),
            },
            "workspace.create" => {
                let (w, t, p) = FakePeer::make_workspace(&mut st, req.s("cwd"), req.s("label"), Value::Null);
                Ok(json!({ "workspace": ws_out(&w), "tab": tab_out(&t), "root_pane": pane_out(&p) }))
            }
            "workspace.close" => {
                if !st.arr("workspaces").iter().any(|w| w.s("workspace_id") == wid) { return Err(err("workspace_not_found", format!("workspace {wid} not found"))); }
                arr(&mut st, "panes").retain(|p| p.s("workspace_id") != wid);
                arr(&mut st, "tabs").retain(|t| t.s("workspace_id") != wid);
                arr(&mut st, "workspaces").retain(|w| w.s("workspace_id") != wid);
                Ok(json!({ "ok": true }))
            }
            "workspace.focus" | "tab.focus" | "agent.focus" | "pane.env" => Ok(json!({ "ok": true })),
            "tab.create" => {
                if !st.arr("workspaces").iter().any(|w| w.s("workspace_id") == wid) { return Err(err("workspace_not_found", format!("workspace {wid} not found"))); }
                let n = st.arr("tabs").iter().filter(|t| t.s("workspace_id") == wid).count() + 1;
                let t = json!({ "tab_id": format!("{wid}:t{n}"), "workspace_id": wid, "label": req.s("label") });
                arr(&mut st, "tabs").push(t.clone());
                let p = FakePeer::add_pane(&mut st, t.s("tab_id"), req.s("cwd"));
                Ok(json!({ "tab": tab_out(&t), "root_pane": pane_out(&p) }))
            }
            "tab.close" => {
                if FakePeer::tab_index(&st, &tid).is_none() { return Err(err("tab_not_found", format!("tab {tid} not found"))); }
                FakePeer::drop_tab(&mut st, &tid);
                Ok(json!({ "ok": true }))
            }
            "pane.list" => {
                let ps: Vec<Value> = st.arr("panes").iter().filter(|p| req.at("workspace_id").is_null() || p.s("workspace_id") == wid).map(pane_out).collect();
                Ok(json!({ "panes": ps }))
            }
            "pane.get" => match FakePeer::pane_index(&st, &pid) {
                Some(i) => Ok(json!({ "pane": pane_out(&st.arr("panes")[i]) })),
                None => Err(err("pane_not_found", format!("pane {pid} not found"))),
            },
            "pane.split" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                let tab = st.arr("panes")[i].s("tab_id").to_string();
                let p = FakePeer::add_pane(&mut st, &tab, req.s("cwd"));
                Ok(json!({ "pane": pane_out(&p) }))
            }
            "pane.close" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                arr(&mut st, "panes").remove(i);
                Ok(json!({ "ok": true }))
            }
            "pane.send_text" | "pane.run" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                let text = req.s(if op == "pane.run" { "command" } else { "text" }).to_string();
                arr(&mut st["panes"][i], "typed").push(json!(text));
                Ok(json!({ "ok": true }))
            }
            "pane.read" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                let text: Vec<String> = st.arr("panes")[i].arr("typed").iter().map(text).collect();
                Ok(json!({ "text": text.join("\n") }))
            }
            "pane.process" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                Ok(procs::process_info(&st, &st.arr("panes")[i].clone()))
            }
            "pane.children" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                let agent_pid = st.arr("panes")[i].at("agent").i("pid");
                Ok(json!({ "children": procs::kids(&st, agent_pid) }))
            }
            "agent.list" => Ok(json!({ "agents": st.arr("panes").iter().filter(|p| p.at("agent").is_object()).map(agent_out).collect::<Vec<_>>() })),
            "agent.get" => {
                let target = req.s("target");
                if let Some(i) = st.arr("panes").iter().position(|p| p.at("agent").is_object() && (p.s("pane_id") == target || p.at("agent").s("name") == target)) { script::look(&mut st, i); }
                let found = st.arr("panes").iter().find(|p| p.at("agent").is_object() && (p.s("pane_id") == target || p.at("agent").s("name") == target)).map(agent_out);
                Ok(json!({ "agent": found.unwrap_or(Value::Null) }))
            }
            "agent.start" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                let np = st.i("nextP"); st["nextP"] = json!(np + 1);
                st["panes"][i]["agent"] = json!({ "kind": req.s("kind"), "name": req.s("name"), "status": "idle", "pid": np, "prompts": [], "args": req.at("args").clone() });
                Ok(json!({ "agent": agent_out(&st.arr("panes")[i]) }))
            }
            "agent.prompt" => {
                let target = req.s("target");
                let Some(i) = st.arr("panes").iter().position(|p| p.at("agent").is_object() && (p.s("pane_id") == target || p.at("agent").s("name") == target)) else { return Err(err("agent_not_found", format!("agent {target} not found"))) };
                let mut script = self.script.borrow_mut();
                script::play(&mut st, &mut script, i, req.s("text"));
                Ok(json!({ "ok": true }))
            }
            "agent.keys" => {
                let target = req.s("target");
                let Some(i) = st.arr("panes").iter().position(|p| p.at("agent").is_object() && (p.s("pane_id") == target || p.at("agent").s("name") == target)) else { return Err(err("agent_not_found", format!("agent {target} not found"))) };
                let keys = req.at("keys").as_array().cloned().unwrap_or_default();
                let esc = keys.iter().any(|k| k == "esc");
                let enter = keys.iter().any(|k| k == "enter");
                let status = st.arr("panes")[i].at("agent").s("status").to_string();
                arr(&mut st["panes"][i]["agent"], "keys").extend(keys);
                // As v1.0.0's fake: esc ends a working turn, enter answers a blocked one; the agent goes idle.
                if (status == "blocked" && enter) || (esc && status == "working") { script::bump(&mut st, i, "idle"); }
                Ok(json!({ "ok": true }))
            }
            "agent.quit" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                st["panes"][i]["agent"] = Value::Null;
                Ok(json!({ "ok": true }))
            }
            _ => Err(err("unknown_op", format!("fake Tern does not know: {op}"))),
        }
    }
    fn kids(&self, pid: i64) -> Vec<i64> { procs::kids(&self.st.borrow(), pid) }
    fn wired_to(&self, pid: i64, group: &[i64]) -> Option<bool> { let _ = group; procs::wiring(&self.st.borrow(), pid).wired() }
    fn wiring(&self, pid: i64, group: &[i64]) -> Wiring { let _ = group; procs::wiring(&self.st.borrow(), pid) }
    fn kill(&self, pid: i64) { procs::kill(&mut self.st.borrow_mut(), pid); }
    fn alive(&self, pid: i64) -> Option<bool> { procs::alive(&self.st.borrow(), pid) }
    fn command(&self, pid: i64) -> Option<String> { procs::command(&self.st.borrow(), pid) }
}
impl FakePeer {
    /// The rest of a scripted turn, now (see `answer`'s agent.prompt for how a turn starts).
    pub fn go_on(&self, pane: &str) { let mut st = self.st.borrow_mut(); if let Some(i) = st.arr("panes").iter().position(|p| p.s("pane_id") == pane) { script::go_on(&mut st, i); } }
}
