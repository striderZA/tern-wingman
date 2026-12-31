//! The operations the flow asks of Tern (api.rs: workspaces, tabs, panes, agents), answered on the Tern wire: each is
//! checked against what the board owns (reg.rs), then done with the plugin's few primitives (`pane.list`, `pane.write`,
//! `layout.tab`, `layout.split`, `layout.focus`, `layout.close`). A pane or workspace the board did not open is
//! `pane_not_found` / `workspace_not_found`: nothing here lists, writes to or closes what is yours. Tern has no workspaces
//! (the board keeps its own grouping) and no `agent start`: a tab is opened with the agent's launch (launch.rs).
use super::cli::{err, TernRes};
use super::fallback;
use super::link::Link;
use super::probe::{foreground_of, host_listed};
pub use super::probe::prune_unlisted;
use super::reg::Reg;
use crate::clock::now;
use crate::json::*;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

pub(super) static GUARD: Mutex<()> = Mutex::new(());
/// A tab asks a window, which can take a moment longer than a host call.
pub(super) fn layout_ms() -> u64 { std::env::var("TERN_WINGMAN_LAYOUT_MS").ok().and_then(|s| s.parse().ok()).unwrap_or(8000) }
/// When this serve process started. After a Tern restart or plugin reload the window restores panes in its own time
/// (WNG-70 measured about 8 s), so a pane it does not list yet is unknown, not closed, during this grace.
static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);
/// How long after serve starts a missing pane is unknown rather than closed (tests set TERN_WINGMAN_PANE_GRACE_MS).
pub fn pane_grace_ms() -> u64 { std::env::var("TERN_WINGMAN_PANE_GRACE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(15_000) }
/// Starts the restore grace now: called when this process becomes `serve`, so the grace is measured from its start
/// and not from the first pane question it happens to be asked.
pub fn mark_serve_start() { LazyLock::force(&STARTED); }

/// One op, as one change of the record: whatever it did is saved before the next op looks.
pub fn answer(link: &Link, op: &str, req: &Value) -> TernRes<Value> {
    if op == "agent.quit" { return quit(link, req); }
    let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let mut reg = Reg::load();
    let r = run(link, &mut reg, op, req);
    reg.save();
    r
}
fn gone(id: &str) -> super::cli::TernError { err("pane_not_found", format!("pane {id} not found")) }
pub(super) fn pane_of(reg: &Reg, id: &str) -> TernRes<Value> { reg.pane(id).cloned().ok_or_else(|| gone(id)) }
fn ws_out(w: &Value) -> Value { json!({ "workspace_id": w.at("workspace_id"), "label": w.at("label"), "cwd": w.at("cwd") }) }
fn tab_out(p: &Value) -> Value { json!({ "tab_id": p.at("tab_id"), "workspace_id": p.at("workspace_id"), "label": p.at("label") }) }
fn pane_out(p: &Value) -> Value { json!({ "pane_id": p.at("pane_id"), "workspace_id": p.at("workspace_id"), "tab_id": p.at("tab_id"), "cwd": p.at("cwd"), "agent": p.at("agent").at("kind"), "exited": p.at("exited").clone() }) }
/// Tern's states as the flow reads them: waiting for input is blocked; an agent that left is no agent.
fn status_of(tern: &str) -> &'static str { match tern { "working" => "working", "waiting_input" => "blocked", _ => "idle" } }
pub(super) fn agent_out(p: &Value) -> Value {
    let a = p.at("agent");
    let status = a.s("status");
    let mut o = json!({ "agent": a.at("kind"), "agent_status": status_of(status), "name": a.at("name"), "pane_id": p.at("pane_id"), "workspace_id": p.at("workspace_id"), "tab_id": p.at("tab_id"), "cwd": p.at("cwd"), "state_change_seq": a.at("seq") });
    // No completion while a turn goes, as the flow reads it (turns.rs).
    if status != "working" && !a.at("completion").is_null() { o["completion_seq"] = a.at("completion").clone(); }
    o
}
fn agent_pane(reg: &Reg, target: &str) -> Option<Value> { reg.panes().into_iter().find(|p| p.at("agent").is_object() && (p.s("pane_id") == target || p.at("agent").s("name") == target)) }
pub(super) fn opened(r: &Value) -> TernRes<String> { let p = r.t("pane"); if p.is_empty() { Err(err("plugin_error", "the plugin opened no pane")) } else { Ok(p) } }

pub(super) fn layout(link: &Link, op: &str, params: Value) -> TernRes<Value> { layout_from(link, op, params).map(|(v, _)| v) }
/// A layout op's reply, and whether a window answered it (false: the Tern command line did, which names no tab).
pub(super) fn layout_from(link: &Link, op: &str, params: Value) -> TernRes<(Value, bool)> {
    match link.request_for(op, &params, layout_ms()) {
        // The host said, before it asked any window, that none is there: the rare case the CLI is for. A timeout is not
        // that: the window may have opened the tab after all, and a second tab would run the agent twice.
        Err(e) if e.code == "no_window" => fallback::layout(op, &params).map(|v| (v, false)).map_err(|f| err(&f.code, format!("{}; and the Tern command line: {}", e.message, f.message))),
        r => r.map(|v| (v, true)),
    }
}
pub(super) fn write(link: &Link, real: &str, text: &str, submit: bool) -> TernRes<Value> { link.request("pane.write", &json!({ "pane": real, "text": text, "submit": submit })) }
pub(super) fn real_of(p: &Value) -> TernRes<String> { if p.s("real").is_empty() { Err(err("pane_not_ready", format!("pane {} is not open yet", p.s("pane_id")))) } else { Ok(p.t("real")) } }

fn run(link: &Link, reg: &mut Reg, op: &str, req: &Value) -> TernRes<Value> {
    let pid = req.s("pane_id");
    match op {
        "session.list" => Ok(json!({ "sessions": ["default"] })),
        "workspace.list" => Ok(json!({ "workspaces": reg.workspaces().iter().map(ws_out).collect::<Vec<_>>() })),
        "workspace.get" => reg.workspace(req.s("workspace_id")).map(|w| json!({ "workspace": ws_out(w) })).ok_or_else(|| err("workspace_not_found", format!("workspace {} not found", req.s("workspace_id")))),
        "workspace.create" => {
            let ws = reg.new_workspace(req.s("cwd"), req.s("label"));
            let id = reg.new_pane(&ws, req.s("cwd"), req.s("label"), req.at("env"));
            let (w, p) = (reg.workspace(&ws).cloned().unwrap_or_default(), reg.pane(&id).cloned().unwrap_or_default());
            Ok(json!({ "workspace": ws_out(&w), "tab": tab_out(&p), "root_pane": pane_out(&p) }))
        }
        "tab.create" => {
            let ws = req.s("workspace_id");
            if reg.workspace(ws).is_none() { return Err(err("workspace_not_found", format!("workspace {ws} not found"))); }
            let id = reg.new_pane(ws, req.s("cwd"), req.s("label"), req.at("env"));
            let p = reg.pane(&id).cloned().unwrap_or_default();
            Ok(json!({ "tab": tab_out(&p), "root_pane": pane_out(&p) }))
        }
        "workspace.close" | "workspace.focus" => {
            let ws = req.s("workspace_id");
            if reg.workspace(ws).is_none() { return Err(err("workspace_not_found", format!("workspace {ws} not found"))); }
            let panes: Vec<Value> = reg.panes().into_iter().filter(|p| p.s("workspace_id") == ws).collect();
            if op == "workspace.focus" { if let Some(p) = panes.iter().find(|p| p.b("real")) { layout(link, "layout.focus", json!({ "pane": p.at("real") }))?; } return Ok(json!({ "ok": true })); }
            for p in &panes { if p.b("real") { let _ = layout(link, "layout.close", json!({ "pane": p.at("real") })); } reg.drop_pane(p.s("pane_id")); }
            reg.drop_workspace(ws);
            Ok(json!({ "ok": true }))
        }
        "tab.close" | "pane.close" => {
            let id = if op == "tab.close" { req.s("tab_id") } else { pid };
            let p = pane_of(reg, id)?;
            if p.b("real") { layout(link, "layout.close", json!({ "pane": p.at("real") }))?; }
            reg.drop_pane(id);
            Ok(json!({ "ok": true }))
        }
        "tab.focus" | "agent.focus" => {
            let id = if op == "tab.focus" { req.s("tab_id").to_string() } else { agent_pane(reg, req.s("target")).map(|p| p.t("pane_id")).unwrap_or_else(|| req.t("target")) };
            let p = pane_of(reg, &id)?;
            layout(link, "layout.focus", json!({ "pane": real_of(&p)? }))
        }
        // Exited panes stay on record for the crash gate and reconciliation; they are not open panes the flow lists.
        "pane.list" => Ok(json!({ "panes": reg.panes().iter().filter(|p| p.at("exited").is_null() && (req.at("workspace_id").is_null() || p.s("workspace_id") == req.s("workspace_id"))).map(pane_out).collect::<Vec<_>>() })),
        "pane.get" => pane_of(reg, pid).map(|p| json!({ "pane": pane_out(&p) })),
        // Whether the pane is still listed, as the window's session keeps an exited block listed until it is closed.
        // The host's `tern.pane.list()` excludes exited programs, so it cannot answer this; no window means unknown.
        "pane.listed" => {
            let Some(p) = reg.pane(pid) else { return Ok(json!({ "listed": false })); };
            let real = p.s("real").to_string();
            if real.is_empty() { return Ok(json!({ "listed": Value::Null })); } // not open yet: nothing to ask
            if STARTED.elapsed().as_millis() < pane_grace_ms() as u128 { return Ok(json!({ "listed": Value::Null })); }
            match link.request_for("layout.listed", &json!({ "pane": real }), layout_ms()) {
                Ok(r) => Ok(json!({ "listed": r.t("pane") == real })),
                // With no window, the host's own pane list can confirm a pane is there; leaving it out means only
                // that it is not a running program there (an exited block is left out too), never "closed".
                Err(e) if e.code == "no_window" => Ok(json!({ "listed": host_listed(link, &real)? })),
                Err(e) => Err(e),
            }
        }
        // The board forgets a pane Tern positively no longer lists: nothing can be resumed in it. An unknown pane is a no-op.
        "pane.forget" => { reg.drop_pane(pid); Ok(json!({ "ok": true })) }
        // What the window sees of the pane now: listed/exited, kind/program/busy/at_prompt, and its live agent rows.
        "pane.inspect" => super::spawn::pane(link, reg, pid),
        // What Tern's public process list says runs in the block now: a foreground object, or a supported null when
        // nothing runs; an unavailable probe is an error, never null.
        "pane.foreground" => {
            let p = pane_of(reg, pid)?;
            let real = p.s("real").to_string();
            if real.is_empty() { return Ok(json!({ "foreground": Value::Null })); }
            foreground_of(link, &real)
        }
        "pane.split" => {
            let p = pane_of(reg, pid)?;
            let id = reg.new_pane(p.s("workspace_id"), req.s("cwd"), p.s("label"), req.at("env"));
            let at = layout(link, "layout.split", json!({ "pane": real_of(&p)?, "dir": req.s("direction"), "cwd": req.s("cwd") }));
            match at.and_then(|r| opened(&r)) { Ok(real) => { reg.bind(&id, &real); if let Some(p) = reg.pane_mut(&id) { p["shell"] = json!(true); } Ok(json!({ "pane": pane_out(&reg.pane(&id).cloned().unwrap_or_default()) })) } Err(e) => { reg.drop_pane(&id); Err(e) } }
        }
        // A pane not open yet has no shell to type into: its environment goes with its launch.
        "pane.send_text" | "pane.run" => {
            let p = pane_of(reg, pid)?;
            if !p.b("real") && op == "pane.run" { return Ok(json!({ "ok": true, "pending": true })); }
            write(link, &real_of(&p)?, req.s(if op == "pane.run" { "command" } else { "text" }), op == "pane.run")
        }
        // What a pane shows: only a window can read it (the window half, `layout.read`); the screen, or the history above it too.
        "pane.read" => {
            let p = pane_of(reg, pid)?;
            let r = layout(link, "layout.read", json!({ "pane": real_of(&p)?, "lines": req.at("lines"), "scrollback": req.s("source") != "visible" }))?;
            Ok(json!({ "text": r.at("text") }))
        }
        // Tern does not list what runs beside a pane's program, so the board cannot name a command its agent left behind.
        // An agent Tern reports at rest has none that the board is told of; closing its tab ends whatever it left (the
        // space was only kept for that). An agent in a turn, or a pane with none, is not answered: it counts as in use.
        "pane.children" => {
            let p = pane_of(reg, pid)?;
            if p.at("agent").is_object() && status_of(p.at("agent").s("status")) == "idle" { Ok(json!({ "children": [] })) } else { Err(err("unsupported_op", "Tern does not say what runs beside the pane's program")) }
        }
        "pane.process" => { pane_of(reg, pid)?; Err(err("unsupported_op", format!("Tern does not say {op} to the board"))) }
        "agent.list" => Ok(json!({ "agents": reg.panes().iter().filter(|p| p.at("agent").is_object()).map(agent_out).collect::<Vec<_>>() })),
        "agent.get" => Ok(json!({ "agent": agent_pane(reg, req.s("target")).map(|p| agent_out(&p)).unwrap_or(Value::Null) })),
        "agent.start" => super::spawn::start(link, reg, req),
        "agent.abandon" => super::spawn::abandon(link, reg, pid),
        "agent.prompt" => {
            let target = req.s("target");
            let Some(p) = agent_pane(reg, target) else { return Err(err("agent_not_found", format!("agent {target} not found"))) };
            write(link, &real_of(&p)?, req.s("text"), true)
        }
        "agent.keys" => {
            let target = req.s("target");
            let Some(p) = agent_pane(reg, target) else { return Err(err("agent_not_found", format!("agent {target} not found"))) };
            let mut typed = String::new();
            for k in req.arr("keys") {
                let raw = k.as_str().unwrap_or("");
                typed.push_str(match raw {
                    "esc" | "escape" | "Escape" => "\x1b",
                    "enter" | "return" | "Enter" | "Return" | "KPEnter" | "kp_enter" | "numpad_enter" => "\r",
                    "tab" | "Tab" | "KPTab" | "kp_tab" | "numpad_tab" => "\t",
                    "space" | "Space" => " ",
                    "ctrl+c" | "Ctrl+C" | "ctrl-c" => "\x03",
                    other => return Err(err("unsupported_key", format!("the board cannot send the key {other} to Tern"))),
                });
            }
            write(link, &real_of(&p)?, &typed, false)
        }
        "pane.env" => {
            let p = pane_of(reg, pid)?;
            if p.b("real") { return Err(err("pane_open", format!("pane {pid} is open: its environment was fixed when it started"))); }
            if let (Some(have), Some(more)) = (reg.pane_mut(pid).and_then(|p| p["env"].as_object_mut()), req.at("env").as_object()) { for (k, v) in more { have.insert(k.clone(), v.clone()); } }
            Ok(json!({ "ok": true }))
        }
        "pane.relink" => relink(reg, req),
        _ => Err(err("unknown_op", format!("the board does not know the Tern op {op}"))),
    }
}
/// Names the tab of an agent the board opened (its Tern pane number) through the window half, which renames the tab it is in.
pub fn name_tab(link: &Link, real: &str, name: &str) -> TernRes<Value> { link.request_for("layout.name", &json!({ "pane": real, "name": name }), layout_ms()) }
/// Ends the agent with Ctrl+C and waits for Tern to say it left: gone only when it was seen to go.
fn quit(link: &Link, req: &Value) -> TernRes<Value> {
    let id = req.s("pane_id");
    {
        let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let reg = Reg::load();
        let p = pane_of(&reg, id)?;
        if !p.at("agent").is_object() { return Ok(json!({ "ok": true })); }
        write(link, &real_of(&p)?, "\x03", false)?;
    }
    let until = std::time::Instant::now() + std::time::Duration::from_millis(req.i("wait_ms").clamp(0, 30000) as u64);
    let mut second = false;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let reg = Reg::load();
        let Some(p) = reg.pane(id) else { return Ok(json!({ "ok": true })) };
        if !p.at("agent").is_object() { return Ok(json!({ "ok": true })); }
        if !second { second = true; let _ = write(link, p.s("real"), "\x03", false); } // omp wants it twice
        if std::time::Instant::now() >= until { return Err(err("agent_not_exited", format!("the agent in {id} did not leave"))); }
    }
}
/// Relinks that `exec` could not hand over (serve was not up, or did not answer) are applied now: one file per agent name in
/// `<data>/launch/<name>.relink` holding the pane Tern restored it in. Applied and removed; one that names an agent the
/// board did not start is removed unapplied.
pub fn apply_relinks() {
    let dir = crate::store::files::data_dir().join("launch");
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let mut reg = Reg::load();
    for f in rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "relink")) {
        let name = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let real = std::fs::read_to_string(&f).unwrap_or_default().trim().to_string();
        let _ = relink(&mut reg, &json!({ "name": name, "real": real }));
        let _ = std::fs::remove_file(&f);
    }
    reg.save();
}
/// Tern restored the pane an agent ran in and ran its launch again: the board's pane is now that pane. Only an agent the
/// board started is bound, and only to the session it named.
fn relink(reg: &mut Reg, req: &Value) -> TernRes<Value> {
    let name = req.s("name");
    let Some(p) = agent_pane(reg, name) else { return Err(err("agent_not_found", format!("the board started no agent {name}"))) };
    let real = req.t("real");
    if real.is_empty() { return Err(err("bad_pane", "no pane to bind")); }
    reg.bind(p.s("pane_id"), &real);
    if let Some(p) = reg.pane_mut(p.s("pane_id")) { let n = p.at("agent").i("seq") + 1; p["agent"]["seq"] = json!(n); p["agent"]["status"] = json!("idle"); p["agent"]["live"] = Value::Null; }
    Ok(json!({ "pane_id": p.at("pane_id") }))
}
/// Tern's live states are forgotten: a window that was away missed the states Tern changed, so none is shown until Tern
/// says one again. Each pane's `live` is what Tern itself last said (`status` is the board's own guess at start).
pub fn forget_live() {
    let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let mut reg = Reg::load();
    if let Some(panes) = reg.v["panes"].as_object_mut() { for p in panes.values_mut() { if p["agent"].is_object() { p["agent"]["live"] = Value::Null; } } }
    reg.save();
}
/// A thing the plugin heard in Tern. The board's pane it concerns (when it is one of the board's): the caller then lets
/// the flow look at it.
pub fn signal(name: &str, data: &Value) -> Option<String> {
    let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let mut reg = Reg::load();
    let id = reg.by_real(&data.t("pane"))?;
    match name {
        "agent_state" => if let Some(p) = reg.pane_mut(&id) {
            if p.at("agent").is_object() {
                if data.s("new") == "exited" { p["agent"] = Value::Null; p["shell"] = json!(true); } else { let n = p.at("agent").i("seq") + 1; p["agent"]["seq"] = json!(n); p["agent"]["status"] = data.at("new").clone(); p["agent"]["live"] = data.at("new").clone(); p["shell"] = json!(false); }
            }
        },
        "agent_finished" => match data.s("result") {
            "closed" => reg.drop_pane(&id),
            "exited" => if let Some(p) = reg.pane_mut(&id) { if p.at("agent").is_object() { p["agent"] = Value::Null; } p["shell"] = json!(true); },
            _ => if let Some(p) = reg.pane_mut(&id) { if p.at("agent").is_object() { let n = p.at("agent").i("completion") + 1; p["agent"]["completion"] = json!(n); } },
        },
        // The exit stays on the pane (status and time) until reconciliation decides what it was; the program is gone.
        "pane_exited" => if let Some(p) = reg.pane_mut(&id) { p["exited"] = json!({ "status": data.at("status").clone(), "at": now() }); p["agent"] = Value::Null; p["shell"] = json!(false); },
        // A closed pane is gone for good: nothing can be resumed in it.
        "pane_closed" => reg.drop_pane(&id),
        _ => return None,
    }
    reg.save();
    Some(id)
}
