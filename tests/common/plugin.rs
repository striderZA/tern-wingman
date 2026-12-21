//! A stand-in for the Tern plugin on the wire (core/tern/wire.rs), for tests of `serve` and of the ops: lines go in and out
//! through channels, no process and no Tern. `Wire` is the plugin's end of a `serve`; `Host` answers a `Link`'s requests the
//! way the host half would, and records what it was asked.
use std::io::{Read, Write};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tw_core::json::*;
use tw_core::tern::cli::TernRes;
use tw_core::tern::link::Link;
use tw_core::tern::wire::res_line;

/// Bytes into `serve` from the plugin: blocks for more, ends when the sender is dropped (the daemon stopped).
pub struct In(Receiver<Vec<u8>>, Vec<u8>);
impl Read for In {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.1.is_empty() { match self.0.recv() { Ok(b) => self.1 = b, Err(_) => return Ok(0) } }
        let n = buf.len().min(self.1.len());
        buf[..n].copy_from_slice(&self.1[..n]);
        self.1.drain(..n);
        Ok(n)
    }
}
/// Bytes out of `serve` to the plugin, one whole write at a time.
pub struct Out(Sender<Vec<u8>>);
impl Write for Out {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.send(b.to_vec()).map_err(|_| std::io::ErrorKind::BrokenPipe)?; Ok(b.len()) }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}
/// The plugin's end: lines to serve, lines from it.
pub struct Wire { to: Option<Sender<Vec<u8>>>, from: Receiver<Vec<u8>>, held: Vec<u8> }
pub fn wire() -> (Wire, In, Out) {
    let (to, serve_in) = channel();
    let (serve_out, from) = channel();
    (Wire { to: Some(to), from, held: vec![] }, In(serve_in, vec![]), Out(serve_out))
}
impl Wire {
    pub fn send(&self, v: Value) { self.to.as_ref().unwrap().send(format!("{v}\n").into_bytes()).unwrap(); }
    pub fn send_raw(&self, line: &str) { self.to.as_ref().unwrap().send(format!("{line}\n").into_bytes()).unwrap(); }
    /// The daemon stopped: serve's input ends.
    pub fn close(&mut self) { self.to = None; }
    /// The next line serve wrote, within `ms`.
    pub fn next(&mut self, ms: u64) -> Option<Value> {
        let until = std::time::Instant::now() + Duration::from_millis(ms);
        loop {
            if let Some(i) = self.held.iter().position(|b| *b == b'\n') { let line: Vec<u8> = self.held.drain(..=i).collect(); return serde_json::from_slice(&line).ok(); }
            let left = until.saturating_duration_since(std::time::Instant::now());
            match self.from.recv_timeout(left) { Ok(b) => self.held.extend(b), Err(_) => return None }
        }
    }
    /// Lines until one of type `t`.
    pub fn until(&mut self, t: &str, ms: u64) -> Option<Value> {
        let end = std::time::Instant::now() + Duration::from_millis(ms);
        while let Some(v) = self.next(end.saturating_duration_since(std::time::Instant::now()).as_millis() as u64) { if v.s("t") == t { return Some(v); } }
        None
    }
}
/// What a request asked: its op and params.
pub type Asked = Arc<Mutex<Vec<(String, Value)>>>;
/// A host half answering a link: `how` gives the answer for each request (op, params).
pub struct Host { pub link: Arc<Link>, pub asked: Asked }
pub fn host(how: impl Fn(&str, &Value) -> TernRes<Value> + Send + 'static) -> Host {
    let (out, rx) = channel();
    let link = Arc::new(Link::new(Box::new(Out(out))));
    let asked: Asked = Arc::default();
    let (l, a) = (link.clone(), asked.clone());
    std::thread::spawn(move || {
        let mut held: Vec<u8> = vec![];
        while let Ok(b) = rx.recv() {
            held.extend(b);
            while let Some(i) = held.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = held.drain(..=i).collect();
                let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
                if v.s("t") != "req" { continue; }
                a.lock().unwrap().push((v.t("op"), v.at("params").clone()));
                let r = how(v.s("op"), v.at("params"));
                let _ = res_line(v.at("id").as_u64().unwrap(), &r); // the wire form of the answer
                l.resolve(v.at("id").as_u64().unwrap(), r);
            }
        }
    });
    Host { link, asked }
}
