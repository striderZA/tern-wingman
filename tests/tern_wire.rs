//! The wire between the Tern plugin and `serve`, from the plugin's side (a fake one, common/plugin.rs): the version
//! handshake, what ends serve and what does not, one `serve` per home, the board's view as Tern nodes, a task typed into the
//! dock, requests that wait for their answers, and the relay that gives a detached runner the same reach as the loop.
use crate::common::*;
use plugin::{host, wire, Wire};
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::thread::JoinHandle;
use tw_board::serve::{run, Opts};
use tw_core::json::*;
use tw_core::tern::cli::err;

fn opts(relay: bool) -> Opts { Opts { binary: "9.9.9".into(), tick_ms: 100, keeper: false, relay } }
fn start(o: Opts) -> (Wire, JoinHandle<i32>) {
    let (w, i, out) = wire();
    (w, std::thread::spawn(move || run(i, out, &o)))
}
fn hello(w: &mut Wire) -> Value { w.send(json!({ "t": "hello", "protocol": tw_core::tern::wire::PROTOCOL, "plugin": "0.1.0" })); w.until("hello", 5000).expect("serve answers the hello") }
fn key(w: &Wire, name: &str, text: Option<&str>) { w.send(json!({ "t": "key", "key": { "name": name, "text": text, "ctrl": false, "alt": false, "shift": false, "meta": false }, "window": "" })); }

#[test]
fn the_handshake_tells_each_side_the_others_protocol_and_version() {
    let _w = bare_world();
    let (mut p, h) = start(opts(false));
    let a = hello(&mut p);
    assert_eq!((a.i("protocol") as u32, a.s("binary")), (tw_core::tern::wire::PROTOCOL, "9.9.9"));
    p.close();
    assert_eq!(h.join().unwrap(), 0, "the wire closing ends serve cleanly");
}
#[test]
fn a_plugin_of_another_protocol_is_refused_and_serve_ends_without_going_on() {
    let _w = bare_world();
    let (mut p, h) = start(opts(false));
    p.send(json!({ "t": "hello", "protocol": 99, "plugin": "7.0.0" }));
    let r = p.until("refuse", 5000).expect("refused");
    assert!(r.s("reason").contains("99") && r.s("reason").contains("9.9.9"), "{r}");
    assert_eq!(h.join().unwrap(), 2);
    // Nor does anything but a hello start it.
    let (mut p, h) = start(opts(false));
    p.send(json!({ "t": "open", "window": "", "cwd": "", "cols": 80, "rows": 24 }));
    assert!(p.until("refuse", 5000).is_some());
    assert_eq!(h.join().unwrap(), 2);
}
#[test]
fn a_second_serve_for_one_home_says_so_and_ends() {
    let _w = bare_world();
    let (mut a, ha) = start(opts(false));
    hello(&mut a);
    let (mut b, hb) = start(opts(false));
    b.send(json!({ "t": "hello", "protocol": tw_core::tern::wire::PROTOCOL, "plugin": "0.1.0" }));
    let r = b.until("refuse", 5000).expect("refused");
    assert!(r.s("reason").contains("another"), "{r}");
    assert_eq!(hb.join().unwrap(), 3);
    a.close();
    assert_eq!(ha.join().unwrap(), 0);
}
#[test]
fn a_bad_line_is_ignored_and_the_board_view_is_valid_tern_nodes() {
    let w = world();
    let (mut p, h) = start(opts(false));
    hello(&mut p);
    p.send_raw("this is not json");
    p.send_raw("{\"t\":\"nonsense\"}");
    p.send(json!({ "t": "open", "window": "", "cwd": w.root.display().to_string(), "cols": 120, "rows": 30 }));
    let v = p.until("view", 10000).expect("a view after open");
    assert_eq!(v.s("title"), "Wingman");
    let parsed = tern_sdk::ui::View::<()>::from_json(v.at("view")).expect("Tern's own reader takes the view");
    let regions = parsed.regions();
    assert!(regions[0].is_some() && regions[1].is_some());
    p.close();
    h.join().unwrap();
}
#[test]
fn a_task_typed_in_the_dock_appears_in_the_table() {
    let w = world();
    let (mut p, h) = start(opts(false));
    hello(&mut p);
    p.send(json!({ "t": "open", "window": "", "cwd": w.root.display().to_string(), "cols": 120, "rows": 30 }));
    for c in "Write notes".chars() { key(&p, &c.to_string(), Some(&c.to_string())); }
    key(&p, "enter", None);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let mut found = false;
    while !found && std::time::Instant::now() < until {
        if let Some(v) = p.until("view", 2000) { found = v.at("view").to_string().contains("\"Write notes\""); }
    }
    assert!(found, "the new task is a row of the table");
    // An approve button of a row that is not there does nothing and does not end serve.
    p.send(json!({ "t": "event", "ev": { "ev": "action", "act": "approve", "item": "nope/1" }, "window": "" }));
    p.send(json!({ "t": "open", "window": "", "cwd": "", "cols": 80, "rows": 24 }));
    assert!(p.until("view", 5000).is_some());
    p.close();
    assert_eq!(h.join().unwrap(), 0);
}
#[test]
fn two_board_blocks_keep_their_own_state_and_a_closed_one_is_forgotten() {
    let w = world();
    let (mut p, h) = start(opts(false));
    hello(&mut p);
    let root = w.root.display().to_string();
    p.send(json!({ "t": "open", "window": "", "cwd": root, "cols": 120, "rows": 30, "pane": "7" }));
    p.send(json!({ "t": "open", "window": "", "cwd": root, "cols": 120, "rows": 30, "pane": "8" }));
    let key_to = |p: &Wire, pane: &str, name: &str, text: Option<&str>| p.send(json!({ "t": "key", "key": { "name": name, "text": text, "ctrl": false, "alt": false, "shift": false, "meta": false }, "window": "", "pane": pane }));
    for c in "Only in eight".chars() { key_to(&p, "8", &c.to_string(), Some(&c.to_string())); }
    key_to(&p, "8", "enter", None);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let mut in8 = false;
    while !in8 && std::time::Instant::now() < until {
        let Some(v) = p.until("view", 2000) else { continue };
        if v.s("pane") == "8" { in8 |= v.at("view").to_string().contains("\"Only in eight\""); }
    }
    assert!(in8, "the task is a row of board 8");
    // Board 8's keys were never board 7's draft; once 7 is closed, nothing of it is sent.
    // serve handles the wire in order and answers each message in that order. A view of pane 7 may still come from its own
    // ticks before serve has handled the close, so the first barrier (pane 10, opened after the close) only marks the point
    // after which the close is handled. The key to pane 7 and the second barrier (pane 11) come after it: any view of pane 7
    // before pane 11's view is a leak of the closed board.
    p.send(json!({ "t": "close", "pane": "7" }));
    p.send(json!({ "t": "open", "window": "", "cwd": root, "cols": 120, "rows": 30, "pane": "10" }));
    let mut barrier10 = false;
    while let Some(v) = p.next(5000) {
        if v.s("t") == "view" && v.s("pane") == "10" { barrier10 = true; break; }
    }
    assert!(barrier10, "the first barrier board got its view");
    key_to(&p, "7", "y", Some("y"));
    p.send(json!({ "t": "open", "window": "", "cwd": root, "cols": 120, "rows": 30, "pane": "11" }));
    let mut barrier11 = false;
    let mut leaked = false;
    while let Some(v) = p.next(5000) {
        if v.s("t") != "view" { continue; }
        if v.s("pane") == "11" { barrier11 = true; break; }
        if v.s("pane") == "7" { leaked = true; }
    }
    assert!(barrier11, "the second barrier board got its view");
    assert!(!leaked, "a closed board's keys are dropped and it gets no more views");
    p.close();
    assert_eq!(h.join().unwrap(), 0);
}
#[test]
fn closing_a_board_asks_for_its_own_pane_even_when_another_board_opened_later() {
    let w = world();
    let (mut p, h) = start(opts(false));
    hello(&mut p);
    let root = w.root.display().to_string();
    p.send(json!({ "t": "open", "window": "", "cwd": root, "cols": 120, "rows": 30, "pane": "7" }));
    p.send(json!({ "t": "open", "window": "", "cwd": root, "cols": 120, "rows": 30, "pane": "8" }));
    while p.next(500).is_some() {}
    for _ in 0..2 { p.send(json!({ "t": "key", "key": { "name": "c", "text": null, "ctrl": true, "alt": false, "shift": false, "meta": false }, "window": "", "pane": "7" })); }
    let req = p.until("req", 5000).expect("the board asks its pane to close");
    assert_eq!((req.s("op"), req.at("params").s("pane")), ("block.exit", "7"));
    p.close();
    h.join().unwrap();
}
#[test]
fn requests_wait_for_their_own_answer_whatever_the_order() {
    let _w = bare_world();
    let h = host(|op, _| { if op == "slow" { std::thread::sleep(std::time::Duration::from_millis(200)); } Ok(json!({ "op": op })) });
    let (l1, l2) = (h.link.clone(), h.link.clone());
    let a = std::thread::spawn(move || l1.request("slow", &json!({})));
    std::thread::sleep(std::time::Duration::from_millis(30));
    let b = l2.request("fast", &json!({})).unwrap();
    assert_eq!(b.s("op"), "fast");
    assert_eq!(a.join().unwrap().unwrap().s("op"), "slow");
}
#[test]
fn a_request_times_out_and_a_late_answer_is_dropped_and_a_closed_wire_fails_those_waiting() {
    let _w = bare_world();
    let h = host(|op, _| { std::thread::sleep(std::time::Duration::from_millis(300)); if op == "bad" { Err(err("pane_not_found", "no such pane")) } else { Ok(json!({})) } });
    let e = h.link.request_for("x", &json!({}), 40).unwrap_err();
    assert_eq!(e.code, "timeout");
    assert!(!h.link.resolve(1, Ok(json!({}))), "nobody waits for it any more");
    assert_eq!(h.link.request("bad", &json!({})).unwrap_err().code, "pane_not_found", "a plugin's own error keeps its code");
    let l = h.link.clone();
    let waiting = std::thread::spawn(move || l.request("y", &json!({})));
    std::thread::sleep(std::time::Duration::from_millis(50));
    h.link.close("the plugin closed the wire");
    assert_eq!(waiting.join().unwrap().unwrap_err().code, "disconnected");
    assert_eq!(h.link.request("z", &json!({})).unwrap_err().code, "disconnected", "none is taken after");
}
#[test]
fn a_detached_runner_reaches_tern_through_serve_and_only_with_its_secret() {
    let w = world();
    let (mut p, h) = start(opts(true));
    hello(&mut p);
    let ws = tw_core::tern::relay::call("workspace.create", &json!({ "cwd": w.root.display().to_string(), "label": "T", "env": { "A": "b" } })).unwrap();
    let pane = ws.at("root_pane").t("pane_id");
    assert!(!pane.is_empty());
    let start = std::thread::spawn({ let pane = pane.clone(); move || tw_core::tern::relay::call("agent.start", &json!({ "name": "tw-x-1", "kind": "omp", "pane_id": pane, "args": ["--session-id", "abc"] })) });
    let req = p.until("req", 5000).expect("serve asks the plugin to open the tab");
    assert_eq!(req.s("op"), "layout.tab");
    assert_eq!(req.at("params").at("argv").as_array().unwrap()[0], "omp");
    p.send(json!({ "t": "res", "id": req.at("id"), "ok": true, "result": { "pane": "41" } }));
    assert_eq!(start.join().unwrap().unwrap().at("agent").s("name"), "tw-x-1");
    // Anything but serve's secret is denied.
    let f = tw_core::store::files::read_obj(&tw_core::store::files::data_dir().join("serve.json")).unwrap();
    let mut s = std::net::TcpStream::connect(("127.0.0.1", f.i("port") as u16)).unwrap();
    writeln!(s, "{}", json!({ "token": "guess", "op": "pane.list", "input": {} })).unwrap();
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).unwrap();
    assert!(line.contains("denied"), "{line}");
    p.close();
    h.join().unwrap();
    assert!(!tw_core::tern::relay::available(), "no serve, no relay");
}

#[test]
fn a_child_that_inherits_stdout_cannot_write_into_the_wire() {
    // The same test, run again as the "serve" that took its stdout (a child process of this test).
    if std::env::var("TW_STDOUT_CHILD").as_deref() == Ok("1") {
        let mut wire = tw_core::sys::take_stdout().unwrap();
        let (sh, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
        let _ = std::process::Command::new(sh).args([flag, "echo JUNK"]).status(); // inherits stdout, as a job or git does
        writeln!(wire, "{{\"t\":\"hello\"}}").unwrap();
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "tern_wire::a_child_that_inherits_stdout_cannot_write_into_the_wire", "--nocapture", "--test-threads=1"])
        .env("TW_STDOUT_CHILD", "1").output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("{\"t\":\"hello\"}"), "the wire got its line: {text}");
    assert!(!text.contains("JUNK"), "nothing a child printed reached the wire: {text}");
}

#[test]
fn the_bell_goes_to_the_plugin_as_a_line_for_the_block_s_pane() {
    let v: serde_json::Value = serde_json::from_str(&tw_core::tern::wire::bell_line("7")).unwrap();
    assert_eq!((v["t"].as_str(), v["pane"].as_str(), v["text"].as_str()), (Some("bell"), Some("7"), Some("A task needs you")));
}
#[test]
fn the_repo_sidebar_is_sent_on_change_and_stands_when_the_board_closes() {
    let w = world();
    w.add("Fix the login");
    let (mut p, h) = start(opts(false));
    hello(&mut p);
    p.send(json!({ "t": "open", "window": "", "cwd": w.root.display().to_string(), "cols": 120, "rows": 30, "pane": "7" }));
    let open = p.until("sidebar", 10000).expect("the sidebar is sent once the board is open");
    let repos = open["data"]["repos"].as_array().expect("the sidebar lists repos");
    assert_eq!(repos.len(), 1, "the one task's repo: {open}");
    assert_eq!(repos[0]["tasks"].as_array().map(Vec::len), Some(1), "the one live task: {open}");
    // Ticks go on while nothing changes: the same sidebar is not sent again.
    assert!(p.until("sidebar", 1500).is_none(), "an unchanged sidebar is not sent again");
    // Closing the board changes no rows (they are read from this home without it), so nothing is sent.
    p.send(json!({ "t": "close", "pane": "7" }));
    let after = p.until("sidebar", 2500);
    assert!(after.is_none(), "closing the board must not change the sidebar: {after:?}");
    p.close();
    h.join().unwrap();
}

/// Lines until one of type `t`, keeping every other line in `other` (`Wire::until` drops them).
fn until_keep(p: &mut plugin::Wire, t: &str, ms: u64, other: &mut Vec<Value>) -> Option<Value> {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    while let Some(v) = p.next(end.saturating_duration_since(std::time::Instant::now()).as_millis() as u64) {
        if v.s("t") == t { return Some(v); }
        other.push(v);
    }
    None
}

#[test]
fn the_sidebar_gives_tern_s_live_omp_state_only_while_the_window_is_there_and_moves_no_tab() {
    let w = world();
    let id = w.add("Fix the login");
    tw_flow::store::tasks::patch(&id, |t| t.put("link", json!({ "pane": "tp5" }))).unwrap();
    let mut reg = tw_core::tern::reg::Reg::load();
    reg.v["panes"]["tp5"] = json!({ "pane_id": "tp5", "real": "5", "agent": { "seq": 0, "status": "idle" } });
    reg.save();
    let before = task(&id);
    let (mut p, h) = start(opts(false));
    hello(&mut p);
    p.send(json!({ "t": "open", "window": "", "cwd": w.root.display().to_string(), "cols": 120, "rows": 30, "pane": "7" }));
    let mut other = vec![];
    let open = until_keep(&mut p, "sidebar", 10000, &mut other).expect("the sidebar is sent once the board is open");
    let worker = &open["data"]["repos"][0]["tasks"][0]["worker"];
    assert_eq!(worker["pane"], json!("5"), "the worker's tab is open: its row is clickable: {open}");
    assert_eq!(worker["omp"], Value::Null, "no window has beaten yet, so no live state is shown: {open}");
    // The window beats: from now on Tern's states are heard.
    p.send(json!({ "t": "signal", "name": "window", "data": {} }));
    assert!(until_keep(&mut p, "sidebar", 1500, &mut other).is_none(), "the window's beat alone changes nothing in the sidebar");
    p.send(json!({ "t": "signal", "name": "agent_state", "data": { "pane": "5", "old": "idle", "new": "working" } }));
    let working = until_keep(&mut p, "sidebar", 5000, &mut other).expect("a Tern state that changed is sent at once");
    assert_eq!(working["data"]["repos"][0]["tasks"][0]["worker"]["omp"], json!("working"), "{working}");
    p.send(json!({ "t": "signal", "name": "agent_state", "data": { "pane": "5", "old": "working", "new": "waiting_input" } }));
    let waiting = until_keep(&mut p, "sidebar", 5000, &mut other).expect("the next state is sent too");
    assert_eq!(waiting["data"]["repos"][0]["tasks"][0]["worker"]["omp"], json!("waiting"), "{waiting}");
    // The window stops beating: its last state is no longer shown, and is not guessed as still current.
    let stale = until_keep(&mut p, "sidebar", 12000, &mut other).expect("the state goes once the window has not beaten for 10 seconds");
    assert_eq!(stale["data"]["repos"][0]["tasks"][0]["worker"]["omp"], Value::Null, "{stale}");
    // The window is back: the state it missed is not brought back; only a state Tern says now is shown.
    p.send(json!({ "t": "signal", "name": "window", "data": {} }));
    assert!(until_keep(&mut p, "sidebar", 1500, &mut other).is_none(), "the missed 'waiting' state does not come back");
    p.send(json!({ "t": "signal", "name": "agent_state", "data": { "pane": "5", "old": "waiting_input", "new": "idle" } }));
    let idle = until_keep(&mut p, "sidebar", 5000, &mut other).expect("a state Tern says once the window is back is shown");
    assert_eq!(idle["data"]["repos"][0]["tasks"][0]["worker"]["omp"], json!("idle"), "{idle}");
    // An agent that exited has no state: the row says so, it does not keep the last one.
    p.send(json!({ "t": "signal", "name": "agent_state", "data": { "pane": "5", "old": "idle", "new": "exited" } }));
    let gone = until_keep(&mut p, "sidebar", 5000, &mut other).expect("an exited agent's state is sent");
    assert_eq!(gone["data"]["repos"][0]["tasks"][0]["worker"]["omp"], Value::Null, "{gone}");
    // Nothing the sidebar did moved a tab: no layout request reached the plugin, and the task is the same record.
    assert!(other.iter().all(|v| v.s("t") != "req"), "a layout request was sent during the sidebar's states: {other:?}");
    assert!(until_keep(&mut p, "req", 1500, &mut other).is_none(), "no request after the states either");
    assert_eq!(task(&id), before, "the task record is unchanged by the sidebar's states, hook included");
    p.close();
    h.join().unwrap();
}
