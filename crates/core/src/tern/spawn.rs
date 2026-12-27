//! Starting an agent in a board pane (`agent.start`, `agent.abandon`) and reading the window's picture of a pane
//! (`pane.inspect`). This is the one place that types a launch line into a shell: it refuses a pane that still holds a
//! live agent, a running command or an unrelated program (reporting it, never typing), opens a fresh tab for an exited
//! or stale pane, and honors `fresh` for a retry the flow confirmed has no live replacement.
use super::cli::{err, TernRes};
use super::launch::{self, Spec};
use super::link::Link;
use super::ops::{agent_out, layout, layout_from, opened, pane_of, real_of, write};
use super::reg::Reg;
use crate::json::*;

/// The window's picture of a real pane (`layout.inspect`): listed, exited, kind, program, busy, at_prompt and the
/// agents Tern reports on it. No window is `no_window`; a window that answers nothing usable is `bad_answer`.
fn inspect(link: &Link, real: &str) -> TernRes<Value> {
    let r = link.request_for("layout.inspect", &json!({ "pane": real }), super::ops::layout_ms())?;
    let info: Value = serde_json::from_str(&r.t("text")).map_err(|_| err("bad_answer", "the window's pane inspection was not JSON"))?;
    if info.at("listed").as_bool().is_none() { return Err(err("bad_answer", "the window gave no pane inspection")); }
    Ok(info)
}

/// What the window sees of the board's pane now.
pub(super) fn pane(link: &Link, reg: &Reg, id: &str) -> TernRes<Value> {
    let p = pane_of(reg, id)?;
    let real = p.s("real").to_string();
    if real.is_empty() { return Ok(json!({ "listed": false, "real": "", "kind": "", "program": "", "busy": false, "at_prompt": false, "exited": false, "agents": [] })); }
    let mut info = inspect(link, &real)?;
    info["real"] = json!(real);
    Ok(info)
}

/// The board gave up on an agent it tried to start: forget its record and close the failed pane, keeping the board's
/// pane and workspace for the next start.
pub(super) fn abandon(link: &Link, reg: &mut Reg, id: &str) -> TernRes<Value> {
    let p = pane_of(reg, id)?;
    if p.b("real") { let _ = layout(link, "layout.close", json!({ "pane": p.t("real") })); }
    if let Some(p) = reg.pane_mut(id) { p["agent"] = Value::Null; p["exited"] = Value::Null; p["real"] = Value::Null; p["shell"] = json!(false); }
    Ok(json!({ "ok": true }))
}

/// The tab opens here, running the agent's launch. An agent that is already there is never started twice unless a
/// confirmed retry asks for `fresh`.
pub(super) fn start(link: &Link, reg: &mut Reg, req: &Value) -> TernRes<Value> {
    let kind = req.s("kind");
    if let Err(e) = crate::agents::start::ensure_startable(kind) { return Err(err("adapter_not_ready", e.msg)); }
    let id = req.s("pane_id");
    let p = pane_of(reg, id)?;
    let fresh = req.b("fresh");
    // `fresh` closes and replaces the pane (a retry after the board confirmed no live replacement); a pane whose
    // recorded agent is still there is never started twice without it.
    if p.at("agent").is_object() && !fresh { return Err(err("agent_running", format!("pane {id} already has its agent {}: end it first", p.at("agent").s("name")))); }
    let name = req.s("name");
    if !launch::name_ok(name) { return Err(err("bad_name", format!("`{name}` is not a name the board gives an agent"))); }
    let program = crate::agents::kinds::program(req.s("kind")).to_string();
    let mut env: Vec<(String, String)> = p.at("env").as_object().map(|e| e.iter().map(|(k, v)| (k.clone(), text(v))).collect()).unwrap_or_default();
    env.extend(req.at("env").as_object().map(|e| e.iter().map(|(k, v)| (k.clone(), text(v))).collect::<Vec<_>>()).unwrap_or_default());
    let args = strings(req.at("args"));
    // A launch Tern may restore must be interactive and carry no prompt: refuse before a tab is opened or anything is typed.
    launch::check_omp_launch(&program, &args).map_err(|m| err("bad_launch", m))?;
    // The session this launch names (omp's `--session-id`, or `--resume`): a restore of the pane must name the same.
    let session = args.windows(2).find(|w| w[0] == "--session-id" || w[0] == "--resume").map(|w| w[1].clone()).unwrap_or_default();
    let spec = Spec { name: name.into(), program, args, env, cwd: p.t("cwd"), session };
    launch::write_spec(&spec).map_err(|m| err("bad_launch", m))?;
    let argv = launch::argv(&spec);
    // A pane whose program exited has no shell left to take the launch line: close the dead block and start a fresh
    // tab in the same workspace for the same board pane. A live pane is reused only when the window shows a clean
    // shell at its prompt (or one the board just opened or saw return to its shell); a pane still holding an older or
    // unrelated program is reported, never typed into.
    let exited = p.at("exited").is_object();
    let mut open_fresh = !p.b("real") || exited || fresh;
    let mut close = p.b("real") && (exited || fresh);
    if p.b("real") && !exited && !fresh {
        match inspect(link, &p.t("real")) {
            Ok(info) if !info.b("listed") => { open_fresh = true; } // stale: nothing to close, a fresh tab takes the launch
            Ok(info) if info.b("exited") => { open_fresh = true; close = true; }
            Ok(info) => {
                if let Some(what) = super::inspect::occupied(&info) {
                    return Err(err("pane_busy", format!("its terminal is still in use: {what}. The board did not type the launch into it; end what is running there or close its terminal, then retry.")));
                }
                if info.at("at_prompt").as_bool() == Some(false) && !p.b("shell") {
                    return Err(err("pane_busy", "its terminal is still in use: not at its shell prompt. The board did not type the launch into it; end what is running there or close its terminal, then retry."));
                }
            }
            Err(e) if e.code == "no_window" => {
                if !p.b("shell") {
                    return Err(err("pane_busy", "the board could not confirm its terminal was at a shell prompt (no Tern window answers) and did not type the launch into it. Open a Tern window or close its terminal, then retry."));
                }
            }
            Err(e) => return Err(err("pane_unchecked", format!("the board could not check its terminal before launching ({e}); nothing was typed. Try again when Tern answers."))),
        }
    }
    if close { let _ = layout(link, "layout.close", json!({ "pane": p.t("real") })); }
    let reused = !open_fresh;
    // A tab the window opened with the board's name (layout.tab) is one whose title the board marks. A tab reused on a restart
    // keeps what it was (its mark stays, and a shell is not named), so `named` is set only when the tab is opened here.
    let mut named = None;
    let real = if reused {
        write(link, &real_of(&p)?, &launch::command_line(&argv), true)?; // a shell left at its prompt
        p.t("real")
    } else {
        let (v, from_window) = layout_from(link, "layout.tab", json!({ "cwd": p.at("cwd"), "name": p.at("label"), "argv": argv, "command": launch::command_line(&argv) }))?;
        named = Some(from_window && !p.s("label").is_empty());
        opened(&v)?
    };
    reg.bind(id, &real);
    if let Some(p) = reg.pane_mut(id) {
        p["agent"] = json!({ "kind": req.at("kind"), "name": name, "status": "idle", "seq": 1, "completion": Value::Null });
        p["exited"] = Value::Null; // an agent started again in the pane is not its earlier exit
        p["shell"] = json!(false); // it hosts the agent now, not a shell free for a launch
        if let Some(n) = named { p["named"] = json!(n); }
    }
    Ok(json!({ "agent": agent_out(&reg.pane(id).cloned().unwrap_or_default()) }))
}
