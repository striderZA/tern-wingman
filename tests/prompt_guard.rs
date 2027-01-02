//! Prompt-replay guards (WNG-64 P4): a board launch Tern may restore is interactive and carries no prompt; a print-mode
//! or prompt-carrying launch is refused before a tab opens or a line is typed; a restored print-mode pane is reported
//! and never relaunched; a restored interactive launch keeps its same-session reconnect without a prompt or a duplicate.
use crate::common::*;
use plugin::{host, Host};
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tw_core::json::*;
use tw_core::tern::launch::{self, Spec};
use tw_core::tern::ops;
use tw_flow::exec::{plan, Plan};

fn spec(session: &str) -> Spec {
    Spec { name: "tw-a-1".into(), program: "omp".into(), args: ["--session-id", session, "--auto-approve", "-e", "hook.ts"].map(String::from).to_vec(), env: vec![], cwd: String::new(), session: session.into() }
}
fn args(a: &[&str]) -> Vec<String> { a.iter().map(|s| s.to_string()).collect() }

fn fake() -> Host {
    let n = AtomicU64::new(40);
    host(move |op, p| match op {
        "layout.tab" | "layout.split" => Ok(json!({ "pane": (n.fetch_add(1, Ordering::SeqCst) + 1).to_string() })),
        "layout.inspect" => {
            let info = json!({ "listed": true, "kind": "terminal", "program": "pwsh", "busy": false, "at_prompt": true, "exited": false, "agents": [] });
            Ok(json!({ "pane": p.at("pane"), "text": info.to_string() }))
        }
        "pane.list" => Ok(json!({ "panes": [] })),
        _ => Ok(json!({})),
    })
}
fn ops_of(h: &Host) -> Vec<String> { h.asked.lock().unwrap().iter().map(|(o, _)| o.clone()).collect() }
/// A workspace with one pane not open yet, and its agent started: (pane id, real pane).
fn started(h: &Host, w: &World, name: &str) -> (String, String) {
    let ws = ops::answer(&h.link, "workspace.create", &json!({ "cwd": w.root.display().to_string(), "label": "T", "env": { "A": "1" } })).unwrap();
    let pane = ws.at("root_pane").t("pane_id");
    ops::answer(&h.link, "pane.env", &json!({ "pane_id": pane, "env": { "TMPDIR": "/t" } })).unwrap();
    let a = ops::answer(&h.link, "agent.start", &json!({ "name": name, "kind": "omp", "pane_id": pane, "args": ["--session-id", "s-1", "--auto-approve"] })).unwrap();
    assert_eq!(a.at("agent").s("name"), name);
    let real = h.asked.lock().unwrap().iter().filter(|(o, _)| o == "layout.tab").count();
    (pane, (40 + real).to_string())
}

#[test]
fn a_print_mode_or_prompt_launch_spec_is_refused_on_a_first_run_and_on_a_restore() {
    let _w = bare_world();
    for bad in [
        vec!["-p", "List all .ts files"],
        vec!["--print", "do it"],
        vec!["--goal", "Investigate"],
        vec!["List all .ts files"],
        vec!["--continue"],
    ] {
        let mut s = spec("s-1");
        s.args = bad.iter().map(|a| a.to_string()).collect::<Vec<_>>().into_iter().chain(["--session-id".to_string(), "s-1".to_string()]).collect();
        assert!(launch::write_spec(&s).is_err(), "{bad:?}");
        assert!(launch::read_spec("tw-a-1").is_none(), "nothing was written for {bad:?}");
        let first = plan(&s, &[]).unwrap_err();
        assert!(first.contains("nothing was started"), "{bad:?}: {first}");
        let back = plan(&s, &args(&["--resume", "C:/omp/sessions/2026_s-1.jsonl"])).unwrap_err();
        assert!(back.contains("nothing was started"), "{bad:?}: {back}");
    }
    // An interactive launch restores the same session once, with no prompt and no duplicate session flag.
    let s = spec("s-1");
    let back = plan(&s, &args(&["--restore", "C:/omp/sessions/2026_s-1.jsonl"])).unwrap();
    assert!(back.relink);
    assert_eq!(back.args.iter().filter(|a| ["--session-id", "--resume", "--restore", "--fork"].contains(&a.as_str())).count(), 1);
    assert!(back.args.contains(&"--restore".to_string()) && !back.args.contains(&"--session-id".to_string()));
    assert_eq!(plan(&s, &[]).unwrap(), Plan { program: "omp".into(), args: s.args.clone(), relink: false });
}

#[test]
fn a_print_mode_or_prompt_launch_is_refused_before_a_tab_is_opened_or_a_line_typed() {
    let w = world();
    let h = fake();
    let ws = ops::answer(&h.link, "workspace.create", &json!({ "cwd": w.root.display().to_string(), "label": "T" })).unwrap();
    let pane = ws.at("root_pane").t("pane_id");
    for bad in [json!(["-p", "List all .ts files"]), json!(["--print", "do it"]), json!(["List all .ts files"]), json!(["--goal", "Investigate"]), json!(["--continue"]), json!(["--restore", "C:/s.jsonl"])] {
        let e = ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-1", "kind": "omp", "pane_id": pane, "args": bad })).unwrap_err();
        assert_eq!(e.code, "bad_launch", "{bad}");
        assert!(e.message.contains("nothing was started"), "{}", e.message);
        assert!(launch::read_spec("tw-a-1").is_none(), "no launch was written for {bad}");
    }
    assert!(ops_of(&h).is_empty(), "no tab was opened and nothing was typed: {:?}", ops_of(&h));
    ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-1", "kind": "omp", "pane_id": pane, "args": ["--session-id", "s-1", "--auto-approve"] })).unwrap();
    assert_eq!(launch::read_spec("tw-a-1").unwrap().args, ["--session-id", "s-1", "--auto-approve"]);
}

#[test]
fn a_restored_print_mode_pane_is_reported_and_never_relaunched() {
    let w = world();
    let n = AtomicU64::new(40);
    let info: Arc<Mutex<Value>> = Arc::new(Mutex::new(json!({
        "listed": true, "kind": "terminal", "program": "pwsh", "busy": false, "at_prompt": true, "exited": false, "agents": []
    })));
    let i2 = info.clone();
    let h = host(move |op, p| match op {
        "layout.tab" => Ok(json!({ "pane": (n.fetch_add(1, Ordering::SeqCst) + 1).to_string() })),
        "layout.inspect" => Ok(json!({ "pane": p.at("pane"), "text": i2.lock().unwrap().to_string() })),
        "pane.list" => Ok(json!({ "panes": [] })),
        _ => Ok(json!({})),
    });
    let (pane, real) = started(&h, &w, "tw-a-1");
    ops::signal("agent_state", &json!({ "pane": real, "new": "exited" }));
    *info.lock().unwrap() = json!({
        "listed": true, "kind": "agent", "program": "omp", "busy": false, "at_prompt": false, "exited": false,
        "agents": [{ "pane": real, "command": "omp -p 'List all .ts files' --restore 'C:/s/2026_s-1.jsonl'", "state": "idle", "omp_session_file": "" }]
    });
    let asked = h.asked.lock().unwrap().len();
    let e = ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-2", "kind": "omp", "pane_id": pane, "args": ["--resume", "s-1"] })).unwrap_err();
    assert_eq!(e.code, "pane_busy", "{}", e.message);
    assert!(e.message.contains("print mode") && e.message.contains("did not type"), "{}", e.message);
    let tail: Vec<String> = h.asked.lock().unwrap()[asked..].iter().map(|(o, _)| o.clone()).collect();
    assert_eq!(tail, vec!["layout.inspect"], "the restored pane was checked and nothing was typed or opened: {tail:?}");
}
