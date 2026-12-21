//! How a process that is not `serve` (a detached runner, the launcher's exec, a command) reaches Tern: through the running
//! `serve` of this home. `serve` listens on loopback and writes its port and a secret to `<data>/serve.json`; a caller
//! sends one line `{token, op, input}` and reads one line back. The secret is readable by this user only, and `serve`
//! answers only ops it would do itself (ops.rs), so the relay opens nothing the wire does not.
use super::cli::{err, TernRes};
use super::link::Link;
use crate::json::*;
use crate::store::files::{data_dir, read_obj, write_private};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

fn file() -> std::path::PathBuf { data_dir().join("serve.json") }
fn endpoint() -> Option<(u16, String)> {
    let o = read_obj(&file())?;
    if !crate::store::files::marker_alive(&Value::Object(o.clone())) { return None; }
    Some((o.i("port") as u16, o.t("token")))
}
/// Whether a `serve` of this home is up to ask.
pub fn available() -> bool { endpoint().is_some() }
pub fn call(op: &str, req: &Value) -> TernRes<Value> {
    let Some((port, token)) = endpoint() else { return Err(super::cli::not_connected()) };
    let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|e| err("not_connected", format!("serve does not answer: {e}")))?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(40)));
    writeln!(s, "{}", json!({ "token": token, "op": op, "input": req })).map_err(|e| err("not_connected", e.to_string()))?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).map_err(|e| err("timeout", format!("serve did not answer {op}: {e}")))?;
    let v: Value = serde_json::from_str(&line).map_err(|_| err("bad_answer", "serve's answer was not JSON"))?;
    if v.b("ok") { Ok(v.at("result").clone()) } else { Err(err(&v.t("code"), v.t("message"))) }
}
/// Serves the relay until the process ends; the port and secret are written for the callers. `serve`'s own marker (its
/// pid and start) says whether the file is of a living process.
pub fn serve(link: Arc<Link>) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let token = crate::util::random_hex(24);
    let mut me = crate::store::files::marker();
    me.put("port", listener.local_addr()?.port()); me.put("token", token.as_str());
    write_private(&file(), Value::Object(me).to_string().as_bytes()).map_err(|e| std::io::Error::other(e.msg))?;
    std::thread::Builder::new().name("relay".into()).spawn(move || {
        for conn in listener.incoming().flatten() {
            let (link, token) = (link.clone(), token.clone());
            let _ = std::thread::Builder::new().name("relay-call".into()).spawn(move || one(conn, &link, &token));
        }
    })?;
    Ok(())
}
fn one(conn: TcpStream, link: &Link, token: &str) {
    let mut line = String::new();
    let Ok(mut out) = conn.try_clone() else { return };
    if BufReader::new(conn).read_line(&mut line).is_err() { return; }
    let v: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
    let r = if v.s("token") != token { Err(err("denied", "wrong secret")) } else { super::ops::answer(link, v.s("op"), v.at("input")) };
    let reply = match r { Ok(x) => json!({ "ok": true, "result": x }), Err(e) => json!({ "ok": false, "code": e.code, "message": e.message }) };
    let _ = writeln!(out, "{reply}");
}
pub fn stop() { let _ = std::fs::remove_file(file()); }
