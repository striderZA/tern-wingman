//! Tern probes outside the request/response ops: the public `tern process BLOCK --json` foreground surface, the host
//! pane list fallback when no window answers, and the restart sweep that drops registry mappings the window confirms
//! are gone. A supported null foreground and an unavailable probe stay distinct; an unanswered window drops nothing.
use super::cli::{err, TernRes};
use super::fallback;
use super::link::Link;
use super::ops::{layout_ms, GUARD};
use super::reg::Reg;
use crate::json::*;

/// `tern process BLOCK --json`. A supported null foreground stays null; a command line without `process` or one that
/// did not answer is an error (probe unavailable).
pub(super) fn foreground_of(_link: &Link, real: &str) -> TernRes<Value> {
    let out = fallback::run(&["process".into(), real.into(), "--json".into()]).map_err(|e| {
        let low = e.message.to_lowercase();
        if low.contains("unknown command") || low.contains("unknown argument") || low.contains("unrecognized") || low.contains("usage:") {
            err("unsupported_op", format!("this Tern has no `process` command: {}", e.message))
        } else {
            e
        }
    })?;
    let v: Value = serde_json::from_str(&out).map_err(|_| err("bad_answer", format!("`tern process` said: {}", out.trim())))?;
    Ok(json!({ "foreground": v.at("foreground").clone(), "child": v.at("child").clone(), "group": v.at("group").clone() }))
}

/// Whether the host's own pane list (`tern.pane.list()`) has the real pane: Some(true) when there, None when absent or
/// unanswered (the host list cannot tell an exited block from a closed one).
pub(super) fn host_listed(link: &Link, real: &str) -> TernRes<Option<bool>> {
    let r = link.request_for("pane.host_list", &json!({}), layout_ms())?;
    let Some(a) = r.at("panes").as_array() else { return Err(err("bad_answer", "the plugin gave no pane list")); };
    Ok(a.iter().any(|p| p.as_str() == Some(real)).then_some(true))
}

/// Drops registry pane mappings the window positively confirms are gone (after a serve restart, once the restore grace
/// has passed). A pane not listed is kept: an exited block or an unanswered window is not a closed tab. The registry
/// lock is released while the window is asked.
pub fn prune_unlisted(link: &Link) -> TernRes<usize> {
    let snapshot: Vec<(String, String)> = {
        let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let reg = Reg::load();
        reg.panes().iter().filter(|p| !p.s("real").is_empty() && p.at("exited").is_null()).map(|p| (p.t("pane_id"), p.s("real").to_string())).collect()
    };
    let mut lost: Vec<(String, String)> = vec![];
    for (id, real) in snapshot {
        let r = link.request_for("layout.listed", &json!({ "pane": real }), layout_ms())?;
        // Only a real answer naming the pane that is there counts: a bare/empty answer is not confirmation it closed.
        if let Some(at) = r.at("pane").as_str().filter(|s| !s.is_empty()) {
            if at != real { lost.push((id, real)); }
        }
    }
    if lost.is_empty() { return Ok(0); }
    let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let mut reg = Reg::load();
    let mut n = 0;
    for (id, real) in &lost {
        let still = reg.pane(id).is_some_and(|p| p.s("real") == real && p.at("exited").is_null());
        if still { reg.drop_pane(id); n += 1; }
    }
    reg.save();
    Ok(n)
}
