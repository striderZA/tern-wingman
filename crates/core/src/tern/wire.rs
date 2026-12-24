//! The wire between the Tern plugin (Luau, `plugin/`) and `tern-wingman serve`: JSON lines on the child's stdin and
//! stdout, one object per line, the field `t` saying which message. Version 1 is below; a change that an older side would
//! misread raises `PROTOCOL`, and the first message of each side carries it, so the two never talk past each other.
//!
//! plugin to serve:
//!   {"t":"hello","protocol":1,"plugin":"0.1.0"}            first line, once
//!   {"t":"open","window":"","cwd":"C:/repo","cols":120,"rows":30,"pane":"7","from":"3"}   the board block started (or was restored) in this window; `pane` is the block's own, `from` the pane it was opened beside (both optional)
//!   {"t":"key","key":{name,text,ctrl,alt,shift,meta},"window":"","pane":"7"}   a key press or paste in the board block `pane`
//!   {"t":"event","ev":{ev,id,act,item,...},"window":"","pane":"7"}     a user event of the nodes of block `pane` (select, action, focus)
//!   {"t":"resize","pane":"7","cols":120,"rows":30}           the block's size in cells changed
//!   {"t":"close","pane":"7"}                                 the block ended: serve drops that board's state
//! Every board block has its own state in serve, keyed by `pane` (absent: the one board of "").
//!   {"t":"signal","name":"agent_state","data":{...}}        a Tern event the host or the window half heard
//!   {"t":"message","data":{"op":"approve_pane","pane":"7"}}  what the window half asked of the board
//!   {"t":"res","id":3,"ok":true,"result":{...}}              the answer to a request of serve's
//!   {"t":"res","id":3,"ok":false,"error":{"code":"pane_not_found","message":"..."}}
//! serve to plugin:
//!   {"t":"hello","protocol":1,"binary":"0.1.0"}              the answer to hello
//!   {"t":"refuse","reason":"..."}                            the versions do not agree: serve then ends
//!   {"t":"view","pane":"7","view":{main,dock,layer},"title":"...","status":{"state":"blocked","kind":"question","msg":"..."}}
//!   {"t":"sidebar","data":{"repos":[{"repo":"x","tasks":[{"id","title","wingman":{"key","text"},"attention","focus","worker":{"stable","pane","omp"},"reviewer":{…}}]}]}}
//!                                                             the repo sidebar's data (view/sidebar.rs), sent when it changed; the host keeps it for the window half to ask
//!   {"t":"copy","pane":"7","text":"..."}                      put the text on the clipboard (the block's `cx:copy`)
//!   {"t":"req","id":3,"op":"pane.write","params":{...}}      a request the plugin answers with `res`
use super::cli::{err, TernError, TernRes};
use crate::json::*;

pub const PROTOCOL: u32 = 2;

/// A message from the plugin.
#[derive(Debug, Clone, PartialEq)]
pub enum In {
    Hello { protocol: u32, plugin: String },
    Open { window: String, cwd: String, cols: i64, rows: i64, pane: String, from: String },
    Key { key: Value, window: String, pane: String },
    Event { ev: Value, window: String, pane: String },
    Resize { pane: String, cols: i64 },
    Close { pane: String },
    Signal { name: String, data: Value },
    Message { data: Value },
    Res { id: u64, result: Result<Value, TernError> },
}
impl PartialEq for TernError { fn eq(&self, o: &Self) -> bool { self.code == o.code && self.message == o.message } }

/// Reads one line from the plugin. An error says what was wrong with it: the loop reports it and goes on.
pub fn parse_in(line: &str) -> Result<In, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| format!("not JSON: {e}"))?;
    if !v.is_object() { return Err("not an object".into()); }
    let window = || v.t("window");
    match v.s("t") {
        "hello" => Ok(In::Hello { protocol: v.i("protocol") as u32, plugin: v.t("plugin") }),
        "open" => Ok(In::Open { window: window(), cwd: v.t("cwd"), cols: v.i("cols"), rows: v.i("rows"), pane: v.t("pane"), from: v.t("from") }),
        "key" if v.at("key").is_object() => Ok(In::Key { key: v.at("key").clone(), window: window(), pane: v.t("pane") }),
        "event" if v.at("ev").is_object() => Ok(In::Event { ev: v.at("ev").clone(), window: window(), pane: v.t("pane") }),
        "resize" => Ok(In::Resize { pane: v.t("pane"), cols: v.i("cols") }),
        "close" => Ok(In::Close { pane: v.t("pane") }),
        "signal" if !v.s("name").is_empty() => Ok(In::Signal { name: v.t("name"), data: v.at("data").clone() }),
        "message" => Ok(In::Message { data: v.at("data").clone() }),
        "res" if v.at("id").is_u64() => {
            let id = v.at("id").as_u64().unwrap_or(0);
            if v.b("ok") { Ok(In::Res { id, result: Ok(v.at("result").clone()) }) }
            else { Ok(In::Res { id, result: Err(err(&if v.at("error").s("code").is_empty() { "plugin_error".to_string() } else { v.at("error").t("code") }, v.at("error").t("message"))) }) }
        }
        "" => Err("no t".into()),
        other => Err(format!("unknown or malformed message `{other}`")),
    }
}
/// What serve says first: its own protocol, or why it will not go on.
pub fn answer_hello(hello: &In, binary: &str) -> Result<String, String> {
    let In::Hello { protocol, plugin } = hello else { return Err("the first line was not a hello".into()) };
    if *protocol != PROTOCOL { return Err(format!("the plugin {plugin} speaks protocol {protocol}, this tern-wingman {binary} speaks {PROTOCOL}: update both together")); }
    Ok(json!({ "t": "hello", "protocol": PROTOCOL, "binary": binary }).to_string())
}
pub fn refuse(reason: &str) -> String { json!({ "t": "refuse", "reason": reason }).to_string() }
pub fn view_line(pane: &str, view: &Value, title: &str, status: &Value) -> String { json!({ "t": "view", "pane": pane, "view": view, "title": title, "status": status }).to_string() }
/// The text a board block asks the plugin to put on the clipboard.
pub fn copy_line(pane: &str, text: &str) -> String { json!({ "t": "copy", "pane": pane, "text": text }).to_string() }
/// A task newly needs you (`board.notify bell`): the plugin shows it on the board's block as a toast.
pub fn bell_line(pane: &str) -> String { json!({ "t": "bell", "pane": pane, "text": "A task needs you" }).to_string() }
/// The repo sidebar's data, as the board has it now (`view::sidebar`).
pub fn sidebar_line(data: &Value) -> String { json!({ "t": "sidebar", "data": data }).to_string() }
pub fn req_line(id: u64, op: &str, params: &Value) -> String { json!({ "t": "req", "id": id, "op": op, "params": params }).to_string() }
/// A plugin answer as the plugin writes it (the fake peer of the tests, and the Luau half, write exactly this).
pub fn res_line(id: u64, result: &TernRes<Value>) -> String {
    match result {
        Ok(v) => json!({ "t": "res", "id": id, "ok": true, "result": v }).to_string(),
        Err(e) => json!({ "t": "res", "id": id, "ok": false, "error": { "code": e.code, "message": e.message } }).to_string(),
    }
}
