//! A stand-in for the Tern plugin, for tests: no plugin, no terminals, no model calls. Its world is one JSON record
//! (workspaces, tabs, panes, the agents on them, what was typed), answered for in the test's own thread
//! (tern::cli::set_fake), so a test's calls start no program. Operations answer as the plugin does (api.rs reads
//! `workspaces`, `workspace`, `tab`, `root_pane`, `panes`, `pane`, `agents`, `agent`, `text`, `shell_pid`, `children`);
//! an op the model does not know fails with `unknown_op`.
use tw_flow::json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use tw_core::json::*;
use super::{probe, procs, script};
use tw_core::tern::cli::{err, Peer, TernRes};
use tw_core::tern::procs::Wiring;

pub struct FakePeer { pub st: RefCell<Value>, pub script: RefCell<Value> }

impl Default for FakePeer { fn default() -> Self { FakePeer { st: RefCell::new(json!({ "nextW": 1, "nextP": 100, "workspaces": [], "tabs": [], "panes": [], "calls": [] })), script: RefCell::new(json!({})) } } }

fn arr<'a>(v: &'a mut Value, k: &str) -> &'a mut Vec<Value> { if !v.at(k).is_array() { v[k] = json!([]); } v[k].as_array_mut().unwrap() }
fn ws_out(w: &Value) -> Value { let mut o = json!({ "workspace_id": w.at("workspace_id"), "label": w.at("label"), "cwd": w.at("cwd") }); if w.at("worktree").is_object() { o["worktree"] = w.at("worktree").clone(); } o }
fn tab_out(t: &Value) -> Value { json!({ "tab_id": t.at("tab_id"), "workspace_id": t.at("workspace_id"), "label": t.at("label") }) }
fn pane_out(p: &Value) -> Value { json!({ "pane_id": p.at("pane_id"), "workspace_id": p.at("workspace_id"), "tab_id": p.at("tab_id"), "cwd": p.at("cwd"), "agent": p.at("agent").at("kind"), "exited": p.at("exited").clone() }) }
pub(super) fn agent_out(p: &Value) -> Value {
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
        let line = match op {
            // A launch's model and its session flag (`--session-id`, `--resume`) are on its line too, as it was started with.
            "agent.start" => {
                let flags: String = req.at("args").as_array().map(|a| a.windows(2).filter(|w| ["--model", "--resume", "--session-id"].contains(&w[0].as_str().unwrap_or(""))).map(|w| format!(" {} {}", w[0].as_str().unwrap_or(""), w[1].as_str().unwrap_or(""))).collect()).unwrap_or_default();
                format!("agent start {} --kind {} --pane {}{flags}{}", req.s("name"), req.s("kind"), req.s("pane_id"), if req.b("fresh") { " fresh" } else { "" })
            }
            "agent.prompt" => format!("agent prompt {} {}", req.s("target"), req.s("text")),
            "agent.keys" => format!("agent send-keys {} {}", req.s("target"), req.at("keys").as_array().map(|k| k.iter().map(text).collect::<Vec<_>>().join(" ")).unwrap_or_default()),
            _ => op.to_string(),
        };
        arr(&mut st, "calls").push(json!(line));
        let wid = req.s("workspace_id").to_string();
        let tid = req.s("tab_id").to_string();
        let pid = req.s("pane_id").to_string();
        match op {
            "session.list" => if st.b("sessionListFails") { Err(err("not_connected", "Tern does not answer")) } else { Ok(json!({ "sessions": ["default"] })) },
            "workspace.list" => Ok(json!({ "workspaces": st.arr("workspaces").iter().map(ws_out).collect::<Vec<_>>() })),
            "workspace.get" => match st.arr("workspaces").iter().find(|w| w.s("workspace_id") == wid).map(ws_out) {
                Some(w) => Ok(json!({ "workspace": w })),
                None => Err(err("workspace_not_found", format!("workspace {wid} not found"))),
            },
            "workspace.create" => {
                // `workspaceCreateFails`: Tern refuses to make the workspace (the start fails after its worktree exists).
                if st.b("workspaceCreateFails") { return Err(err("unavailable", "Tern does not answer yet")); }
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
            // `paneListFails` / `paneGetFails` / `processInfoFails`: the plugin cannot answer for panes, nor for what runs
            // in them; `infoFails` on one pane: it cannot answer for that pane's processes.
            "pane.list" => {
                if st.b("paneListFails") { return Err(err("timeout", "timed out")); }
                let ps: Vec<Value> = st.arr("panes").iter().filter(|p| p.at("exited").is_null() && (req.at("workspace_id").is_null() || p.s("workspace_id") == wid)).map(pane_out).collect();
                Ok(json!({ "panes": ps }))
            }
            "pane.get" => {
                if st.b("paneGetFails") { return Err(err("timeout", "timed out")); }
                match FakePeer::pane_index(&st, &pid) {
                    Some(i) => Ok(json!({ "pane": pane_out(&st.arr("panes")[i]) })),
                    None => Err(err("pane_not_found", format!("pane {pid} not found"))),
                }
            }
            // Whether Tern's own pane list still holds the pane (`unlisted`: Tern stopped listing it, as on a close).
            "pane.listed" => {
                if st.b("paneListedFails") { return Err(err("timeout", "timed out")); }
                let listed = match FakePeer::pane_index(&st, &pid) { Some(i) => !st.arr("panes")[i].b("unlisted"), None => false };
                Ok(json!({ "listed": listed }))
            }
            "pane.split" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                let tab = st.arr("panes")[i].s("tab_id").to_string();
                let p = FakePeer::add_pane(&mut st, &tab, req.s("cwd"));
                Ok(json!({ "pane": pane_out(&p) }))
            }
            "pane.close" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))); };
                arr(&mut st, "panes").remove(i);
                Ok(json!({ "ok": true }))
            }
            // The board forgets a pane Tern no longer lists; an unknown pane is a no-op.
            "pane.forget" => {
                if let Some(i) = FakePeer::pane_index(&st, &pid) { arr(&mut st, "panes").remove(i); }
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
                // As the ops layer does: an abandoned (closed) pane has no terminal left to read.
                if st.arr("panes")[i].b("abandoned") { return Err(err("pane_not_ready", format!("pane {pid} is not open yet"))); }
                // A test may set the screen the pane shows (or its agent's screen).
                if let Some(screen) = st.arr("panes")[i].at("screen").as_str() { return Ok(json!({ "text": screen })); }
                if let Some(screen) = st.arr("panes")[i].at("agent").at("screen").as_str() { return Ok(json!({ "text": screen })); }
                // A program still booting draws the command that started it (one look less of boot each time, as v1's fake).
                if st.arr("panes")[i].at("agent").i("boot") > 0 {
                    let a = st["panes"][i]["agent"].clone();
                    st["panes"][i]["agent"]["boot"] = json!(a.i("boot") - 1);
                    let args: Vec<String> = a.arr("args").iter().map(text).collect();
                    return Ok(json!({ "text": format!("user@host:~$ {} {}", a.t("kind"), args.join(" ")) }));
                }
                let text: Vec<String> = st.arr("panes")[i].arr("typed").iter().map(text).collect();
                Ok(json!({ "text": text.join("\n") }))
            }
            "pane.process" => {
                if st.b("processInfoFails") { return Err(err("timeout", "timed out")); }
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                if st.arr("panes")[i].b("infoFails") { return Err(err("timeout", "timed out")); }
                let _ = i; Err(err("unsupported_op", "Tern does not say pane.process to the board"))
            }
            "pane.children" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                let agent_pid = st.arr("panes")[i].at("agent").i("pid");
                Ok(json!({ "children": procs::kids(&st, agent_pid) }))
            }
            "agent.list" => Ok(json!({ "agents": st.arr("panes").iter().filter(|p| p.at("agent").is_object()).map(agent_out).collect::<Vec<_>>() })),
            "agent.get" => {
                // A test may make the lookup fail as Tern did when it did not answer (agentGetFails).
                if st.b("agentGetFails") { return Err(err("agent_get_failed", "Tern does not answer for the agent")); }
                let target = req.s("target");
                if let Some(i) = st.arr("panes").iter().position(|p| p.at("agent").is_object() && (p.s("pane_id") == target || p.at("agent").s("name") == target)) { script::look(&mut st, i); }
                let found = st.arr("panes").iter().find(|p| p.at("agent").is_object() && (p.s("pane_id") == target || p.at("agent").s("name") == target)).map(agent_out);
                Ok(json!({ "agent": found.unwrap_or(Value::Null) }))
            }
            "pane.inspect" => {
                if st.b("noWindow") { return Err(err("no_window", "no window has spoken to this plugin yet")); }
                if st.b("probeFails") { return Err(err("timeout", "the Tern window did not answer")); }
                // `probeFailsAfter`: this many looks succeed, then the window stops answering.
                if !st.at("probeFailsAfter").is_null() {
                    let left = st.i("probeFailsAfter");
                    if left > 0 { st["probeFailsAfter"] = json!(left - 1); } else { return Err(err("timeout", "the Tern window did not answer")); }
                }
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))); };
                Ok(probe::pane_probe(&mut st, i))
            }
            "pane.foreground" => {
                if st.b("foregroundFails") { return Err(err("unsupported_op", "this Tern has no process probe")); }
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Err(err("pane_not_found", format!("pane {pid} not found"))) };
                let fg = if st.b("foregroundAgent") && st.arr("panes")[i].at("agent").is_object() {
                    let a = st.arr("panes")[i].at("agent");
                    if st.b("foregroundWindows") {
                        json!({ "pid": a.i("pid"), "name": format!("{}.exe", a.t("kind")), "argv": [], "cwd": st.arr("panes")[i].t("cwd") })
                    } else {
                        json!({ "pid": a.i("pid"), "name": a.t("kind"), "argv": a.at("args"), "cwd": st.arr("panes")[i].t("cwd") })
                    }
                } else {
                    st.arr("panes")[i].at("foreground").clone()
                };
                Ok(json!({ "foreground": fg }))
            }
            "agent.abandon" => {
                let Some(i) = FakePeer::pane_index(&st, &pid) else { return Ok(json!({ "ok": true })); };
                st["panes"][i]["agent"] = Value::Null; st["panes"][i]["exited"] = Value::Null; st["panes"][i]["abandoned"] = json!(true);
                Ok(json!({ "ok": true }))
            }
            "agent.start" => probe::start(&mut st, &req),
            "agent.prompt" => {
                let target = req.s("target");
                let Some(i) = st.arr("panes").iter().position(|p| p.at("agent").is_object() && (p.s("pane_id") == target || p.at("agent").s("name") == target)) else { return Err(err("agent_not_found", format!("agent {target} not found"))) };
                // The box model (v1.0.0's fake): text typed into a program that has not started, or that swallows the
                // next prompt, waits in its box until an enter gets through; `boot` looks are left before it can take it.
                let text = req.s("text").to_string();
                let combined = match st["panes"][i]["agent"].at("box").as_str().map(str::to_string) { Some(b) => format!("{b}\n{text}"), None => text };
                if st["panes"][i]["agent"].i("boot") > 0 || st.i("swallow") > 0 {
                    if st["panes"][i]["agent"].i("boot") <= 0 { st["swallow"] = json!(st.i("swallow") - 1); }
                    st["panes"][i]["agent"]["box"] = json!(combined);
                    return Ok(json!({ "ok": true }));
                }
                st["panes"][i]["agent"]["box"] = Value::Null;
                let mut script = self.script.borrow_mut();
                script::play(&mut st, &mut script, i, &combined);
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
                // An enter with text in the box is submitted, unless the program is deaf to it (`deaf` counts those).
                if enter && st.arr("panes")[i].at("agent").at("box").is_string() {
                    if st.i("deaf") > 0 { st["deaf"] = json!(st.i("deaf") - 1); return Ok(json!({ "ok": true })); }
                    let combined = st["panes"][i]["agent"].s("box").to_string();
                    st["panes"][i]["agent"]["box"] = Value::Null;
                    let mut script = self.script.borrow_mut();
                    script::play(&mut st, &mut script, i, &combined);
                    return Ok(json!({ "ok": true }));
                }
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

/// Tests only: the fake plugin with a look at each operation first. `look` may change the world (as a thing that happens in
/// the middle of a step does, at the same time); it does not run for the operations it makes itself. `refuse` may answer an
/// operation with an error instead of the fake's answer, and runs for every operation.
pub struct Looked {
    pub inner: Rc<FakePeer>,
    pub look: RefCell<Option<Box<dyn Fn(&str, &Value)>>>,
    pub refuse: RefCell<Option<Box<dyn Fn(&str, &Value) -> Option<tw_core::tern::cli::TernError>>>>,
    pub busy: std::cell::Cell<bool>,
}
impl Peer for Looked {
    fn answer(&self, op: &str, args: &[String], input: &str) -> TernRes<Value> {
        let req: Value = serde_json::from_str(input).unwrap_or(json!({}));
        if !self.busy.get() {
            self.busy.set(true);
            if let Some(f) = self.look.borrow().as_ref() { f(op, &req); }
            self.busy.set(false);
        }
        let refused = self.refuse.borrow().as_ref().and_then(|f| f(op, &req));
        if let Some(e) = refused { return Err(e); }
        self.inner.answer(op, args, input)
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.inner.kids(pid) }
    fn wired_to(&self, pid: i64, group: &[i64]) -> Option<bool> { self.inner.wired_to(pid, group) }
    fn wiring(&self, pid: i64, group: &[i64]) -> Wiring { self.inner.wiring(pid, group) }
    fn kill(&self, pid: i64) { self.inner.kill(pid) }
    fn alive(&self, pid: i64) -> Option<bool> { self.inner.alive(pid) }
    fn command(&self, pid: i64) -> Option<String> { self.inner.command(pid) }
}
/// Makes `peer` the plugin of this thread, looked at as `look` and `refuse` say.
pub fn looked(peer: &Rc<FakePeer>, look: Option<Box<dyn Fn(&str, &Value)>>, refuse: Option<Box<dyn Fn(&str, &Value) -> Option<tw_core::tern::cli::TernError>>>) -> Rc<Looked> {
    let l = Rc::new(Looked { inner: peer.clone(), look: RefCell::new(look), refuse: RefCell::new(refuse), busy: std::cell::Cell::new(false) });
    let p: Rc<dyn Peer> = l.clone();
    tw_flow::tern::cli::set_fake(Some(p));
    l
}
