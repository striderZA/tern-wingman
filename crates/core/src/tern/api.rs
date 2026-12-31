//! The pane operations the flow uses, on Tern: one line each, one op per call. Results are the peer's JSON (the fields the
//! flow reads: `pane_id`, `tab_id`, `workspace_id`, `root_pane`, `agent_status`); a failed call is a `TernError` whose
//! `code` the flow matches (`pane_not_found`, `workspace_not_found`). The transport is cli.rs.
use super::cli::{call, connected, TernRes};
use crate::json::*;

/// Whether the session a task was started in (its link's socket) is one Tern lists: v1's `socket_exists` for a session name.
pub fn session_reachable(session: &str) -> bool {
    connected() && Tern::new(None).op("session.list", json!({})).ok().is_some_and(|r| r.arr("sessions").iter().any(|s| s.as_str() == Some(session)))
}

/// The Tern layer as the flow uses it. A value holds the session the operations are for (none: the default session).
#[derive(Debug, Clone, Default)]
pub struct Tern { pub session: Option<String> }

impl Tern {
    pub fn new(session: Option<String>) -> Self { Tern { session } }
    fn op(&self, op: &str, params: Value) -> TernRes<Value> {
        let mut p = params;
        if let Some(s) = &self.session { p["session"] = json!(s); }
        call(op, &[], &p.to_string())
    }
    /// Whether the plugin is reachable at all.
    pub fn alive(&self) -> bool { connected() && self.op("session.list", json!({})).is_ok() }

    pub fn workspaces(&self) -> TernRes<Vec<Value>> { Ok(self.op("workspace.list", json!({}))?.arr("workspaces").to_vec()) }
    pub fn workspace_get(&self, id: &str) -> Option<Value> { self.op("workspace.get", json!({ "workspace_id": id })).ok().map(|r| r.at("workspace").clone()).filter(|v| !v.is_null()) }
    pub fn workspace_create(&self, cwd: &str, label: &str, env: &[(String, String)]) -> TernRes<Value> { self.op("workspace.create", json!({ "cwd": cwd, "label": label, "env": env_obj(env) })) }
    pub fn tab_create(&self, workspace: &str, cwd: &str, label: &str, env: &[(String, String)]) -> TernRes<Value> { self.op("tab.create", json!({ "workspace_id": workspace, "cwd": cwd, "label": label, "env": env_obj(env) })) }
    pub fn tab_close(&self, id: &str) -> Option<Value> { self.op("tab.close", json!({ "tab_id": id })).ok() }

    pub fn panes(&self, workspace: Option<&str>) -> TernRes<Vec<Value>> { Ok(self.op("pane.list", json!({ "workspace_id": workspace }))?.arr("panes").to_vec()) }
    pub fn pane_get(&self, id: &str) -> Option<Value> { self.op("pane.get", json!({ "pane_id": id })).ok().map(|r| r.at("pane").clone()).filter(|v| !v.is_null()) }
    /// Whether Tern's own pane list still holds the board's pane. None: Tern could not be asked (unknown evidence).
    pub fn pane_listed(&self, id: &str) -> Option<bool> { self.pane_listed_res(id).ok().flatten() }
    /// The pane-listing probe with its answer kept apart from an unanswered call: `Ok(None)` is unknown, `Err` is Tern
    /// not answering (or not reachable), never a missing pane.
    pub fn pane_listed_res(&self, id: &str) -> TernRes<Option<bool>> { Ok(self.op("pane.listed", json!({ "pane_id": id }))?.at("listed").as_bool()) }
    /// What Tern's window says of the pane now: listed, exited, kind, program, busy, at_prompt and the agents on it.
    pub fn pane_inspect(&self, id: &str) -> TernRes<Value> { self.op("pane.inspect", json!({ "pane_id": id })) }
    pub fn pane_split(&self, id: &str, cwd: &str, direction: &str, env: &[(String, String)]) -> TernRes<Value> { self.op("pane.split", json!({ "pane_id": id, "cwd": cwd, "direction": direction, "env": env_obj(env) })) }
    /// Adds to the environment the pane's program will start with (a tab not open yet takes it into its launch).
    pub fn pane_env(&self, id: &str, env: &[(String, String)]) -> TernRes<Value> { self.op("pane.env", json!({ "pane_id": id, "env": env_obj(env) })) }
    pub fn pane_close(&self, id: &str) -> Option<Value> { self.op("pane.close", json!({ "pane_id": id })).ok() }
    /// Forgets a board pane that Tern positively no longer lists (its tab was closed): nothing can be resumed in it.
    pub fn pane_forget(&self, id: &str) -> TernRes<Value> { self.op("pane.forget", json!({ "pane_id": id })) }
    pub fn pane_text(&self, id: &str, text: &str) -> TernRes<Value> { self.op("pane.send_text", json!({ "pane_id": id, "text": text })) }
    pub fn pane_read(&self, id: &str, source: &str, lines: Option<i64>) -> TernRes<String> { Ok(self.op("pane.read", json!({ "pane_id": id, "source": source, "lines": lines }))?.t("text")) }
    pub fn process_info(&self, id: &str) -> Option<Value> { self.op("pane.process", json!({ "pane_id": id })).ok() }
    /// What Tern's public process list says runs in the pane: `Ok(Some(foreground))` when a program is there,
    /// `Ok(None)` when Tern supports the probe and answered with `foreground: null` (nothing is running there), and
    /// `Err` when the probe is unavailable or did not answer. A foreground process alone is not evidence a turn started.
    pub fn foreground(&self, id: &str) -> TernRes<Option<Value>> { let r = self.op("pane.foreground", json!({ "pane_id": id }))?; Ok(r.at("foreground").as_object().map(|o| Value::Object(o.clone()))) }
    pub fn shell_pid(&self, id: &str) -> Option<i64> { self.process_info(id).and_then(|i| i.at("shell_pid").as_i64()).filter(|p| *p > 1) }
    pub fn pane_childless(&self, id: &str, agent: &str) -> bool { self.op("pane.children", json!({ "pane_id": id, "agent": agent })).ok().is_some_and(|r| r.arr("children").is_empty()) }
    /// Ends the agent in a pane and waits up to `wait_ms`: whether it is gone.
    pub fn pane_quit(&self, id: &str, wait_ms: i64) -> bool { self.op("agent.quit", json!({ "pane_id": id, "wait_ms": wait_ms })).is_ok() }

    pub fn agents(&self) -> TernRes<Vec<Value>> { Ok(self.op("agent.list", json!({}))?.arr("agents").to_vec()) }
    pub fn agent_get(&self, target: &str) -> TernRes<Option<Value>> { Ok(self.op("agent.get", json!({ "target": target }))?.at("agent").clone().into_opt()) }
    pub fn agent_start(&self, name: &str, kind: &str, pane: &str, extra: &[String], timeout_ms: u64) -> TernRes<Value> { self.op("agent.start", json!({ "name": name, "kind": kind, "pane_id": pane, "args": extra, "timeout_ms": timeout_ms })) }
    /// The same, with `fresh`: close the pane's old block and open a new tab instead of typing into it (a retry after a
    /// launch that never came up, once no live replacement is there).
    pub fn agent_start_ex(&self, name: &str, kind: &str, pane: &str, extra: &[String], timeout_ms: u64, fresh: bool) -> TernRes<Value> {
        self.op("agent.start", json!({ "name": name, "kind": kind, "pane_id": pane, "args": extra, "timeout_ms": timeout_ms, "fresh": fresh }))
    }
    /// The board gave up on an agent it tried to start: forget its record and close the failed pane, keeping the board's
    /// pane and workspace for the next start.
    pub fn agent_abandon(&self, pane: &str) -> TernRes<Value> { self.op("agent.abandon", json!({ "pane_id": pane })) }
    pub fn agent_keys(&self, target: &str, keys: &[&str]) -> TernRes<Value> {
        let normalized: Vec<&str> = keys.iter().map(|k| canonical_key(k)).collect();
        self.op("agent.keys", json!({ "target": target, "keys": normalized }))
    }
    pub fn agent_prompt(&self, target: &str, text: &str) -> TernRes<Value> { self.op("agent.prompt", json!({ "target": target, "text": text })) }
    pub fn agent_focus(&self, target: &str) -> TernRes<Value> { self.op("agent.focus", json!({ "target": target })) }
    pub fn pane_run(&self, id: &str, command: &str) -> TernRes<Value> { self.op("pane.run", json!({ "pane_id": id, "command": command })) }
    /// Whether nothing but the shell runs in the pane.
    pub fn pane_idle(&self, id: &str) -> bool { super::busy::beside_shell(self, id, false).is_empty() }
    pub fn workspace_close(&self, id: &str) -> TernRes<Value> { self.op("workspace.close", json!({ "workspace_id": id })) }
    pub fn workspace_focus(&self, id: &str) -> TernRes<Value> { self.op("workspace.focus", json!({ "workspace_id": id })) }
    pub fn tab_focus(&self, id: &str) -> TernRes<Value> { self.op("tab.focus", json!({ "tab_id": id })) }
    /// The workspace as the peer answers for it, with its error (`workspace_not_found` when it is gone).
    pub fn workspace_result(&self, id: &str) -> TernRes<Value> { self.op("workspace.get", json!({ "workspace_id": id })).map(|r| r.at("workspace").clone()) }
    /// The pane as the peer answers for it, with its error (`pane_not_found` when it is gone).
    pub fn pane_result(&self, id: &str) -> TernRes<Value> { self.op("pane.get", json!({ "pane_id": id })).map(|r| r.at("pane").clone()) }
}

/// One spelling for the key names callers use. Tern's block events name Enter/Tab lowercase (`enter`, `tab`), keypad
/// events may name them by their key or character (`KPEnter`, `\r`, `KPTab`, `\t`), and the Tern CLI's `send keys`
/// accepts `Enter`, `Return`, `Tab`, `Escape`, `Space` but not the keypad names. Canonical names are what our own
/// `agent.keys` op maps to raw terminal input (`enter`, `tab`, `esc`, `ctrl+c`, `space`).
pub fn canonical_key(key: &str) -> &str {
    match key.to_ascii_lowercase().as_str() {
        "enter" | "return" | "kpenter" | "kp_enter" | "numpadenter" | "numpad_enter" | "\r" | "\n" => "enter",
        "tab" | "kptab" | "kp_tab" | "numpad_tab" | "\t" => "tab",
        "esc" | "escape" => "esc",
        "space" | " " => "space",
        "ctrl+c" | "ctrl-c" | "c-c" => "ctrl+c",
        _ => key,
    }
}

/// Whether Tern's process description is the intended agent program (and session, when named). This says the program
/// runs there; it never by itself proves that a brief was submitted or a turn started.
pub fn is_agent_process(fg: &Value, kind: &str, session: &str) -> bool {
    fn base(s: &str) -> &str {
        let f = std::path::Path::new(s).file_name().and_then(|x| x.to_str()).unwrap_or(s);
        if f.len() > 4 && f.get(f.len() - 4..).is_some_and(|s| s.eq_ignore_ascii_case(".exe")) { &f[..f.len() - 4] } else { f }
    }
    fn same(s: &str, want: &str) -> bool { s.eq_ignore_ascii_case(want) }
    let want = crate::agents::kinds::program(kind);
    let argv: Vec<&str> = fg.arr("argv").iter().filter_map(|v| v.as_str()).collect();
    let prog = same(base(fg.s("name")), want)
        || argv.first().is_some_and(|a| same(base(a), want))
        || argv.iter().any(|a| a.split_whitespace().next().is_some_and(|w| same(base(w), want)));
    // Windows Tern reports `name: "omp.exe"` with no argv; an empty argv cannot narrow the session, but a non-empty
    // command line must be the intended session (a different omp in the pane is not this launch).
    let sess = session.is_empty() || argv.is_empty() || argv.iter().any(|a| *a == session || a.contains(session));
    prog && sess
}

fn env_obj(env: &[(String, String)]) -> Value { Value::Object(env.iter().map(|(k, v)| (k.clone(), json!(v))).collect()) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_names_from_tern_surfaces_share_one_canonical_spelling() {
        assert_eq!(canonical_key("Enter"), "enter");
        assert_eq!(canonical_key("KPEnter"), "enter");
        assert_eq!(canonical_key("KPTab"), "tab");
        assert_eq!(canonical_key("Return"), "enter");
        assert_eq!(canonical_key("Escape"), "esc");
        assert_eq!(canonical_key("Space"), "space");
        assert_eq!(canonical_key("\r"), "enter");
        assert_eq!(canonical_key("\t"), "tab");
        assert_eq!(canonical_key("ctrl+C"), "ctrl+c");
    }
    #[test]
    fn agent_process_matches_windows_exe_without_argv_and_linux_session_argv() {
        let win = json!({ "pid": 7, "name": "omp.exe", "argv": [], "cwd": "C:/w" });
        assert!(is_agent_process(&win, "omp", "S1"));
        assert!(!is_agent_process(&json!({ "name": "vim.exe", "argv": [] }), "omp", "S1"));
        let lin = json!({ "name": "omp", "argv": ["omp", "--session-id", "S1"] });
        assert!(is_agent_process(&lin, "omp", "S1"));
        assert!(!is_agent_process(&lin, "omp", "S2"), "a different omp session is not this launch");
    }
}

trait IntoOpt { fn into_opt(self) -> Option<Value>; }
impl IntoOpt for Value { fn into_opt(self) -> Option<Value> { if self.is_null() { None } else { Some(self) } } }

/// What a pane shows, for the last `lines` lines of `source` ("visible" or "recent"): "" when it cannot be read.
pub fn read_screen(api: &Tern, pane: &str, status: Option<&str>, lines: i64) -> String {
    let _ = status;
    api.pane_read(pane, "recent", Some(lines)).unwrap_or_default()
}
