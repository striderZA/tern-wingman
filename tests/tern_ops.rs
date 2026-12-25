//! The native request boundary: what the flow asks of Tern (workspaces, tabs, panes, agents) turned into the plugin's few
//! primitives, and what is refused before the plugin is asked. A fake host half (common/plugin.rs) answers and records.
//! The board opens a tab only with its agent's launch, acts only on panes it opened, never starts a second agent in a pane,
//! and follows a pane Tern restored; the Tern command line is the fallback only for a definite "no window".
use crate::common::*;
use plugin::{host, Host};
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use tw_core::json::*;
use tw_core::tern::cli::err;
use tw_core::tern::{launch, ops};

fn fake() -> Host {
    let n = AtomicU64::new(40);
    host(move |op, _| match op {
        "layout.tab" | "layout.split" => Ok(json!({ "pane": (n.fetch_add(1, Ordering::SeqCst) + 1).to_string() })),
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
fn a_pane_the_board_did_not_open_is_never_listed_written_to_focused_or_closed() {
    let w = world();
    let h = fake();
    let (pane, _) = started(&h, &w, "tw-a-1");
    for (op, req) in [("pane.send_text", json!({ "pane_id": "7", "text": "rm -rf" })), ("pane.run", json!({ "pane_id": "7", "command": "x" })), ("pane.close", json!({ "pane_id": "7" })), ("tab.close", json!({ "tab_id": "7" })), ("tab.focus", json!({ "tab_id": "7" })), ("pane.get", json!({ "pane_id": "7" }))] {
        assert_eq!(ops::answer(&h.link, op, &req).unwrap_err().code, "pane_not_found", "{op}");
    }
    assert_eq!(ops::answer(&h.link, "agent.prompt", &json!({ "target": "7", "text": "x" })).unwrap_err().code, "agent_not_found");
    assert_eq!(ops::answer(&h.link, "workspace.close", &json!({ "workspace_id": "w1" })).unwrap_err().code, "workspace_not_found");
    assert_eq!(ops::answer(&h.link, "nonsense", &json!({})).unwrap_err().code, "unknown_op");
    let listed = ops::answer(&h.link, "pane.list", &json!({})).unwrap();
    assert_eq!(listed.arr("panes").iter().map(|p| p.t("pane_id")).collect::<Vec<_>>(), vec![pane]);
    assert_eq!(ops_of(&h), vec!["layout.tab"], "the plugin was asked for nothing but the one tab");
}
#[test]
fn a_tab_runs_the_agents_own_program_so_tern_knows_it_and_its_environment_is_in_the_launch_not_on_the_line() {
    let w = world();
    let h = fake();
    let (pane, real) = started(&h, &w, "tw-a-1");
    let asked = h.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "a workspace and a tab not open yet ask nothing of the plugin");
    let p = &asked[0].1;
    assert_eq!(asked[0].0, "layout.tab");
    assert_eq!(strings(p.at("argv")), ["omp", "--session-id", "s-1", "--auto-approve"], "Tern knows a pane that runs omp, and starts it again after a restart");
    assert!(p.t("command").starts_with("omp ") && !p.t("command").contains("TMPDIR"), "the task's environment is not on the line");
    let by_session: Value = serde_json::from_str(&std::fs::read_to_string(launch::session_file("s-1")).expect("told by the session too")).unwrap();
    assert_eq!((by_session.s("name"), by_session.at("env").s("TMPDIR")), ("tw-a-1", "/t"), "the plugin finds the launch by the session on the line");
    let spec = launch::read_spec("tw-a-1").expect("the launch was written");
    assert_eq!((spec.program.as_str(), spec.session.as_str(), spec.cwd.as_str()), ("omp", "s-1", w.root.display().to_string().as_str()));
    assert_eq!(spec.args, ["--session-id", "s-1", "--auto-approve"]);
    assert!(spec.env.contains(&("TMPDIR".into(), "/t".into())) && spec.env.contains(&("A".into(), "1".into())));
    // The tab is open: its environment can no longer be changed.
    assert_eq!(ops::answer(&h.link, "pane.env", &json!({ "pane_id": pane, "env": { "X": "1" } })).unwrap_err().code, "pane_open");
    assert_eq!(ops::answer(&h.link, "pane.get", &json!({ "pane_id": pane })).unwrap().at("pane").s("pane_id"), pane);
    let _ = real;
    // A name that could leave the launch folder is refused.
    let ws = ops::answer(&h.link, "workspace.create", &json!({ "cwd": ".", "label": "U" })).unwrap();
    let e = ops::answer(&h.link, "agent.start", &json!({ "name": "../x", "kind": "omp", "pane_id": ws.at("root_pane").t("pane_id"), "args": [] })).unwrap_err();
    assert_eq!(e.code, "bad_name");
}
#[test]
fn an_agent_is_never_started_twice_in_a_pane() {
    let w = world();
    let h = fake();
    let (pane, real) = started(&h, &w, "tw-a-1");
    let again = ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-2", "kind": "omp", "pane_id": pane, "args": [] })).unwrap_err();
    assert_eq!(again.code, "agent_running");
    assert_eq!(ops_of(&h), vec!["layout.tab"]);
    // Once Tern says it left, the shell that is left takes the launch typed in, in the same tab.
    ops::signal("agent_state", &json!({ "pane": real, "new": "exited" }));
    ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-2", "kind": "omp", "pane_id": pane, "args": [] })).unwrap();
    assert_eq!(ops_of(&h), vec!["layout.tab", "pane.write"]);
}
#[test]
fn prompts_and_keys_reach_only_the_agents_pane_and_states_are_what_tern_reported() {
    let w = world();
    let h = fake();
    let (_, real) = started(&h, &w, "tw-a-1");
    ops::answer(&h.link, "agent.prompt", &json!({ "target": "tw-a-1", "text": "go" })).unwrap();
    ops::answer(&h.link, "agent.keys", &json!({ "target": "tw-a-1", "keys": ["esc", "enter"] })).unwrap();
    assert_eq!(ops::answer(&h.link, "agent.keys", &json!({ "target": "tw-a-1", "keys": ["f13"] })).unwrap_err().code, "unsupported_key");
    let asked = h.asked.lock().unwrap().clone();
    assert_eq!((asked[1].1.at("pane").as_str(), asked[1].1.s("text"), asked[1].1.b("submit")), (Some(real.as_str()), "go", true));
    assert_eq!(asked[2].1.s("text"), "\u{1b}\r");
    let status = |h: &Host| ops::answer(&h.link, "agent.get", &json!({ "target": "tw-a-1" })).unwrap().at("agent").clone();
    assert_eq!(status(&h).s("agent_status"), "idle");
    ops::signal("agent_state", &json!({ "pane": real, "new": "working" }));
    let working = status(&h);
    assert_eq!((working.s("agent_status"), working.has("completion_seq")), ("working", false), "no completion while a turn goes");
    ops::signal("agent_state", &json!({ "pane": real, "new": "waiting_input" }));
    assert_eq!(status(&h).s("agent_status"), "blocked");
    ops::signal("agent_state", &json!({ "pane": real, "new": "idle" }));
    ops::signal("agent_finished", &json!({ "pane": real, "result": "done" }));
    assert_eq!(status(&h).i("completion_seq"), 1);
    assert_eq!(ops::signal("agent_state", &json!({ "pane": "999", "new": "working" })), None, "a pane of yours is none of the board's");
}
#[test]
fn quitting_the_agent_is_gone_only_when_tern_says_it_left() {
    let w = world();
    let h = fake();
    let (pane, real) = started(&h, &w, "tw-a-1");
    let e = ops::answer(&h.link, "agent.quit", &json!({ "pane_id": pane, "wait_ms": 300 })).unwrap_err();
    assert_eq!(e.code, "agent_not_exited");
    let (l, p) = (h.link.clone(), pane.clone());
    let quit = std::thread::spawn(move || ops::answer(&l, "agent.quit", &json!({ "pane_id": p, "wait_ms": 5000 })));
    std::thread::sleep(std::time::Duration::from_millis(250));
    ops::signal("agent_state", &json!({ "pane": real, "new": "exited" }));
    assert!(quit.join().unwrap().is_ok());
    assert_eq!(ops::answer(&h.link, "agent.get", &json!({ "target": "tw-a-1" })).unwrap().at("agent"), &Value::Null);
}
#[test]
fn a_pane_tern_restored_is_the_same_pane_of_the_board_and_starts_no_second_agent() {
    let w = world();
    let h = fake();
    let (pane, real) = started(&h, &w, "tw-a-1");
    assert_eq!(ops::answer(&h.link, "pane.relink", &json!({ "name": "tw-other", "real": "77" })).unwrap_err().code, "agent_not_found", "only an agent the board started");
    ops::answer(&h.link, "pane.relink", &json!({ "name": "tw-a-1", "real": "77" })).unwrap();
    assert_eq!(ops::signal("agent_state", &json!({ "pane": real, "new": "working" })), None, "the old number is nobody's now");
    assert_eq!(ops::signal("agent_state", &json!({ "pane": "77", "new": "working" })), Some(pane.clone()), "the board's pane id did not change");
    ops::answer(&h.link, "agent.prompt", &json!({ "target": "tw-a-1", "text": "go on" })).unwrap();
    let asked = h.asked.lock().unwrap().clone();
    assert_eq!(asked.iter().filter(|(o, _)| o == "layout.tab").count(), 1, "one tab was ever opened");
    assert_eq!(asked.last().unwrap().1.at("pane").as_str(), Some("77"));
}
/// Whether the board marks the tab of a pane (`named`), as the registry keeps it; None when the pane is not the board's.
fn named_of(pane: &str) -> Option<bool> { tw_core::tern::reg::Reg::load().pane(pane).map(|p| p.b("named")) }
#[test]
fn a_tab_the_window_named_stays_named_when_its_agent_restarts_in_it() {
    let w = world();
    let h = fake();
    let (pane, real) = started(&h, &w, "tw-a-1");
    assert_eq!(named_of(&pane), Some(true), "the window opened the tab with the board's name");
    assert_eq!(ops::signal("agent_state", &json!({ "pane": real, "new": "exited" })), Some(pane.clone()));
    ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-1", "kind": "omp", "pane_id": pane, "args": ["--session-id", "s-1", "--auto-approve"] })).unwrap();
    assert_eq!(named_of(&pane), Some(true), "a restart writes into the same tab, which keeps its mark");
    assert_eq!(h.asked.lock().unwrap().iter().filter(|(o, _)| o == "layout.tab").count(), 1, "one tab was ever opened");
}
/// A stub for the Tern command line, in the world's own folder: it logs its arguments and prints a pane.
fn stub(w: &World) -> std::path::PathBuf {
    let log = w.base.join("tern-argv.log");
    let (file, body) = if cfg!(windows) { ("tern-stub.cmd", format!("@echo off\r\necho %* >> \"{}\"\r\necho {{\"pane\": 55}}\r\n", log.display())) } else { ("tern-stub.sh", format!("#!/bin/sh\necho \"$@\" >> '{}'\necho '{{\"pane\": 55}}'\n", log.display())) };
    let p = w.base.join(file);
    std::fs::write(&p, body).unwrap();
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap(); }
    p
}
#[test]
fn with_no_window_the_tab_opens_through_the_tern_command_line_and_never_the_real_one() {
    let w = world();
    let h = host(|op, _| if op == "layout.tab" { Err(err("no_window", "no window has spoken")) } else { Ok(json!({})) });
    let ws = ops::answer(&h.link, "workspace.create", &json!({ "cwd": w.root.display().to_string(), "label": "T" })).unwrap();
    let pane = ws.at("root_pane").t("pane_id");
    let start = |n: &str| ops::answer(&h.link, "agent.start", &json!({ "name": n, "kind": "omp", "pane_id": pane, "args": [] }));
    // Under the tests the real `tern` is refused (it would bind to the user's own session).
    unsafe { std::env::remove_var("TERN_WINGMAN_TERN") }
    let e = start("tw-a-1").unwrap_err();
    assert!(e.message.contains("never run"), "{}", e.message);
    // Registered: nothing was opened, so the pane is still not open and the agent can start again.
    let stub = stub(&w);
    unsafe { std::env::set_var("TERN_WINGMAN_TERN", &stub) }
    let r = start("tw-a-1");
    unsafe { std::env::remove_var("TERN_WINGMAN_TERN") }
    r.unwrap();
    let argv = std::fs::read_to_string(w.base.join("tern-argv.log")).unwrap();
    assert!(argv.contains("new tab --json --cwd") && argv.contains("-- ") && argv.contains("-- omp"), "{argv}");
    assert_eq!(ops_of(&h), vec!["layout.tab", "layout.tab"], "the window was asked first, each time");
    assert_eq!(ops::signal("agent_state", &json!({ "pane": "55", "new": "working" })), Some(pane.clone()), "the pane the command line opened is the board's");
    assert_eq!(named_of(&pane), Some(false), "the command line names no tab, so the board does not mark it");
}

#[test]
fn a_timed_out_tab_is_never_opened_a_second_time_by_the_command_line() {
    let w = world();
    let h = host(|op, _| { if op == "layout.tab" { std::thread::sleep(std::time::Duration::from_millis(500)); } Ok(json!({ "pane": "9" })) });
    let ws = ops::answer(&h.link, "workspace.create", &json!({ "cwd": w.root.display().to_string(), "label": "T" })).unwrap();
    let pane = ws.at("root_pane").t("pane_id");
    let stub = stub(&w);
    unsafe { std::env::set_var("TERN_WINGMAN_TERN", &stub); std::env::set_var("TERN_WINGMAN_LAYOUT_MS", "50") }
    let r = ops::answer(&h.link, "agent.start", &json!({ "name": "tw-a-1", "kind": "omp", "pane_id": pane, "args": [] }));
    unsafe { std::env::remove_var("TERN_WINGMAN_TERN"); std::env::remove_var("TERN_WINGMAN_LAYOUT_MS") }
    assert_eq!(r.unwrap_err().code, "timeout", "the window may have opened it: the board does not say it did, nor try again elsewhere");
    assert!(!w.base.join("tern-argv.log").exists(), "the Tern command line was not run");
    assert_eq!(ops::answer(&h.link, "agent.get", &json!({ "target": "tw-a-1" })).unwrap().at("agent"), &Value::Null);
}
#[test]
fn a_relink_exec_could_not_hand_over_is_kept_and_applied_when_serve_is_up() {
    let w = world();
    // exec, back from a restart, with no serve to tell: it writes the pane down (and starts its program, which here cannot start).
    let home = tw_core::store::files::home_dir();
    tw_core::tern::launch::write_spec(&tw_core::tern::launch::Spec { name: "tw-a-1".into(), program: "tw-no-such-program".into(), args: vec!["--session-id".into(), "s-1".into()], env: vec![], cwd: String::new(), session: "s-1".into() }).unwrap();
    unsafe { std::env::set_var("TERN_PANE", "88"); std::env::remove_var("TERN_WINGMAN_HOME") }
    let code = tw_flow::exec::run(&["--home".into(), home.display().to_string(), "tw-a-1".into(), "--resume".into(), "C:/o/2026_s-1.jsonl".into()]);
    unsafe { std::env::remove_var("TERN_PANE") }
    assert_eq!(code, 127, "exec found the launch through --home alone, with TERN_WINGMAN_HOME unset");
    unsafe { std::env::set_var("TERN_WINGMAN_HOME", &home) }
    assert!(tw_core::tern::launch::relink_file("tw-a-1").exists());
    // Serve comes up later: the agent the board started is bound to the restored pane, once.
    let h = fake();
    let (pane, real) = started(&h, &w, "tw-a-1");
    ops::apply_relinks();
    assert_eq!(ops::signal("agent_state", &json!({ "pane": real, "new": "working" })), None);
    assert_eq!(ops::signal("agent_state", &json!({ "pane": "88", "new": "working" })), Some(pane));
    assert!(!tw_core::tern::launch::relink_file("tw-a-1").exists());
    assert_eq!(ops_of(&h), vec!["layout.tab"], "no second agent");
}

#[test]
fn reading_a_pane_the_board_opened_asks_the_window_and_one_it_did_not_open_is_refused() {
    let w = world();
    let n = AtomicU64::new(40);
    let h = host(move |op, p| match op {
        "layout.tab" => Ok(json!({ "pane": (n.fetch_add(1, Ordering::SeqCst) + 1).to_string() })),
        "layout.read" => Ok(json!({ "pane": p.at("pane"), "text": format!("screen of {} scrollback={}", p.s("pane"), p.b("scrollback")) })),
        _ => Ok(json!({})),
    });
    let (pane, real) = started(&h, &w, "tw-a-1");
    // Open (the tab is opened with the agent's launch); the read is asked of the window by the real pane's number.
    let seen = ops::answer(&h.link, "pane.read", &json!({ "pane_id": pane, "source": "visible" })).unwrap();
    assert_eq!(seen.s("text"), format!("screen of {real} scrollback=false"));
    let seen = ops::answer(&h.link, "pane.read", &json!({ "pane_id": pane, "source": "recent", "lines": 20 })).unwrap();
    assert!(seen.s("text").ends_with("scrollback=true"));
    assert_eq!(ops::answer(&h.link, "pane.read", &json!({ "pane_id": "7", "source": "visible" })).unwrap_err().code, "pane_not_found");
}

#[test]
fn nothing_is_said_to_run_beside_an_agent_at_rest_and_an_agent_in_a_turn_is_never_called_childless() {
    let w = world();
    let h = fake();
    let (pane, real) = started(&h, &w, "tw-a-1");
    let children = |h: &Host| ops::answer(&h.link, "pane.children", &json!({ "pane_id": pane, "agent": "omp" }));
    ops::signal("agent_state", &json!({ "pane": real, "new": "idle" }));
    assert!(children(&h).unwrap().arr("children").is_empty());
    ops::signal("agent_state", &json!({ "pane": real, "new": "working" }));
    assert_eq!(children(&h).unwrap_err().code, "unsupported_op");
    assert_eq!(ops::answer(&h.link, "pane.children", &json!({ "pane_id": "7" })).unwrap_err().code, "pane_not_found");
}

#[test]
fn an_opencode_turn_is_counted_once_when_it_goes_from_working_to_idle_and_its_exit_ends_the_agent() {
    let w = world();
    let h = fake();
    launch::set_listing(Some(Err("no session yet".into())));
    let ws = ops::answer(&h.link, "workspace.create", &json!({ "cwd": w.root.display().to_string(), "label": "T" })).unwrap();
    let pane = ws.at("root_pane").t("pane_id");
    ops::answer(&h.link, "agent.start", &json!({ "name": "tw-oc-1", "kind": "opencode", "pane_id": pane, "args": ["--auto", "-m", "anthropic/claude-opus-5-5"] })).unwrap();
    let real = (40 + h.asked.lock().unwrap().iter().filter(|(o, _)| o == "layout.tab").count()).to_string();
    let status = |h: &Host| ops::answer(&h.link, "agent.get", &json!({ "target": "tw-oc-1" })).unwrap().at("agent").clone();
    ops::signal("agent_state", &json!({ "pane": real, "old": "idle", "new": "working" }));
    ops::signal("agent_state", &json!({ "pane": real, "old": "working", "new": "idle" }));
    ops::signal("agent_finished", &json!({ "pane": real, "result": "done" }));
    assert_eq!(status(&h).i("completion_seq"), 1, "one turn, counted once: agent_finished is not a second count for OpenCode");
    ops::signal("agent_state", &json!({ "pane": real, "old": "idle", "new": "idle" }));
    ops::signal("agent_state", &json!({ "pane": real, "old": "working", "new": "waiting_input" }));
    assert_eq!(status(&h).i("completion_seq"), 1, "idle without a working turn and a wait for the user are no completion");
    ops::signal("agent_finished", &json!({ "pane": real, "result": "exited" }));
    assert!(ops::answer(&h.link, "agent.get", &json!({ "target": "tw-oc-1" })).unwrap().at("agent").is_null(), "an exit ends the agent");
    launch::set_listing(None);
}

fn opencode_started(h: &Host, w: &World, name: &str) -> (String, String) {
    let ws = ops::answer(&h.link, "workspace.create", &json!({ "cwd": w.root.display().to_string(), "label": "T" })).unwrap();
    let pane = ws.at("root_pane").t("pane_id");
    ops::answer(&h.link, "agent.start", &json!({ "name": name, "kind": "opencode", "pane_id": pane, "args": ["--auto", "-m", "anthropic/claude-opus-5-5"] })).unwrap();
    (pane, (40 + h.asked.lock().unwrap().iter().filter(|(o, _)| o == "layout.tab").count()).to_string())
}
#[test]
fn an_opencode_turn_that_waits_for_the_user_or_has_no_old_state_still_ends_once() {
    let w = world();
    let h = fake();
    launch::set_listing(Some(Err("no session yet".into())));
    let (_, real) = opencode_started(&h, &w, "tw-oc-2");
    let completion = |h: &Host| ops::answer(&h.link, "agent.get", &json!({ "target": "tw-oc-2" })).unwrap().at("agent").i("completion_seq");
    ops::signal("agent_state", &json!({ "pane": real, "new": "working" }));
    ops::signal("agent_state", &json!({ "pane": real, "old": "working", "new": "waiting_input" }));
    assert_eq!(completion(&h), 0, "a wait for the user is not the end of the turn");
    ops::signal("agent_state", &json!({ "pane": real, "old": "waiting_input", "new": "idle" }));
    assert_eq!(completion(&h), 1, "working, waiting, then idle is one turn");
    ops::signal("agent_state", &json!({ "pane": real, "new": "working" }));
    ops::signal("agent_state", &json!({ "pane": real, "new": "idle" }));
    assert_eq!(completion(&h), 2, "a turn whose state arrives with no old one still ends once");
    launch::set_listing(None);
}
#[test]
fn a_tern_exit_keeps_the_launch_record_and_only_a_board_stop_removes_it() {
    let w = world();
    let h = fake();
    launch::set_listing(Some(Err("no session yet".into())));
    let (_, real) = opencode_started(&h, &w, "tw-oc-3");
    assert_eq!(launch::name_of_pane(&real).as_deref(), Some("tw-oc-3"), "the tab's launch is recorded for a restart");
    ops::signal("agent_state", &json!({ "pane": real, "new": "exited" }));
    assert_eq!(launch::name_of_pane(&real).as_deref(), Some("tw-oc-3"), "Tern reporting an exit (a shutdown too) keeps the record a restart needs");
    let pane = ops::answer(&h.link, "agent.get", &json!({ "target": "tw-oc-3" })).unwrap().at("agent").clone();
    assert!(pane.is_null(), "the agent is gone");
    let (pane4, opened) = opencode_started(&h, &w, "tw-oc-4");
    let l = h.link.clone();
    let quit = std::thread::spawn(move || ops::answer(&l, "agent.quit", &json!({ "pane_id": pane4, "wait_ms": 5000 })));
    std::thread::sleep(std::time::Duration::from_millis(250));
    ops::signal("agent_state", &json!({ "pane": opened, "new": "exited" }));
    assert!(quit.join().unwrap().is_ok());
    assert_eq!(launch::name_of_pane(&opened), None, "a stop the board asked for removes the record: no later pane reuses it");
    launch::set_listing(None);
}
#[test]
fn a_working_opencode_pane_learns_its_session_from_its_folder_through_signal() {
    let w = world();
    let h = fake();
    let (_, real) = opencode_started(&h, &w, "tw-oc-5");
    let listing = json!([{ "id": "ses_learn_1", "created": 9_999_999_999_999i64, "directory": w.root.display().to_string() }]).to_string();
    launch::set_listing(Some(Ok(listing)));
    ops::signal("agent_state", &json!({ "pane": real, "old": "idle", "new": "working" }));
    launch::set_listing(None);
    assert_eq!(launch::read_spec("tw-oc-5").unwrap().session, "ses_learn_1", "the working state learns the one session its folder shows");
    assert_eq!(launch::name_of_pane(&real).as_deref(), Some("tw-oc-5"), "the pane record stays for the restart");
}
