//! The omp adapter: how it is started (one session id, resume, access, model and effort), its per-launch extension, and
//! how its session file is read back (outcome, error class, tokens), including that a turn's end is handled once.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tw_flow::agents::{adapter, read_tokens, read_turn, start};
use tw_flow::json::*;

fn line(file: &Path, o: Value) { use std::io::Write; let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap(); writeln!(f, "{o}").unwrap(); }
fn iso(at: i64) -> String { tw_flow::clock::iso(at) }
fn header(file: &Path, id: &str) {
    line(file, json!({ "type": "title", "v": 1, "title": "" }));
    line(file, json!({ "type": "session", "version": 3, "id": id, "timestamp": iso(1_700_000_000_000), "cwd": "C:\\w" }));
}
fn prompt(file: &Path, at: i64, text: &str) { line(file, json!({ "type": "message", "id": format!("u{at}"), "timestamp": iso(at), "message": { "role": "user", "content": [{ "type": "text", "text": text }] } })); }
fn reply(file: &Path, at: i64, stop: &str, text: &str, extra: Value) {
    let mut m = json!({ "role": "assistant", "model": "m", "stopReason": stop, "content": [{ "type": "thinking", "thinking": "hm" }, { "type": "text", "text": text }], "usage": { "input": 100, "output": 10, "cacheRead": 5, "cacheWrite": 0 } });
    for (k, v) in extra.as_object().cloned().unwrap_or_default() { m[k] = v; }
    line(file, json!({ "type": "message", "id": format!("a{at}"), "timestamp": iso(at), "message": m }));
}
fn tool_result(file: &Path, at: i64) { line(file, json!({ "type": "message", "id": format!("t{at}"), "timestamp": iso(at), "message": { "role": "toolResult", "content": [{ "type": "text", "text": "ok" }] } })); }
fn turn(file: &Path) -> read_turn::Turn { read_turn::read_turn("omp", file, read_turn::TAIL).expect("a turn") }
fn new_file(w: &World, name: &str) -> PathBuf { w.base.join(name) }

#[test]
fn a_new_task_starts_under_its_own_session_id_and_a_resume_reopens_that_id_only() {
    let _w = world();
    let id = adapter::new_session("omp").unwrap();
    assert!(id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase() || c == '-'), "{id}");
    let fresh = start::start_args("omp", &start::StartOpts { session: id.clone(), ..Default::default() }).unwrap();
    assert_eq!(&fresh[..2], ["--session-id", id.as_str()]);
    assert!(!fresh.contains(&"--resume".to_string()));
    let back = start::start_args("omp", &start::StartOpts { resume: id.clone(), session: "ignored".into(), ..Default::default() }).unwrap();
    assert_eq!(&back[..2], ["--resume", id.as_str()]);
    assert!(!back.iter().any(|a| a == "--session-id" || a == "ignored"), "{back:?}");
    assert_ne!(adapter::new_session("omp"), adapter::new_session("omp")); // one id for each launch
}

#[test]
fn access_model_and_effort_are_omps_own_flags_and_an_unsupported_access_is_refused() {
    let _w = world();
    let args = |access: &str, model: &str, effort: &str| start::start_args("omp", &start::StartOpts { access: access.into(), model: model.into(), effort: effort.into(), ..Default::default() });
    assert_eq!(args("full", "", "").unwrap(), ["--auto-approve"]);
    assert_eq!(args("ask", "", "").unwrap(), ["--approval-mode", "always-ask"]);
    let e = args("auto", "", "").unwrap_err().msg;
    assert!(e.contains("omp cannot be started with access \"auto\""), "{e}");
    assert_eq!(args("full", "saga/Qwen3.5", "persistent").unwrap(), ["--auto-approve", "--model", "saga/Qwen3.5", "--thinking", "persistent"]);
    assert!(args("full", "", "default").unwrap() == ["--auto-approve"]); // `default` gives no flag
    // every level the program names is one of its efforts, `persistent` included
    let said = tw_flow::agents::efforts::read(tw_flow::agents::kinds::EffortsRead::Help, "--thinking", "      --thinking=<value>                Set thinking level: off, minimal, low, medium, high, xhigh, max, persistent, auto\n      --service-tier=<value>            x\n");
    assert_eq!(said.levels, ["off", "minimal", "low", "medium", "high", "xhigh", "max", "persistent", "auto"]);
    assert_eq!(tw_flow::agents::kinds::kind("omp").unwrap().efforts, said.levels.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn omp_is_the_only_kind_the_board_can_start() {
    assert_eq!(tw_flow::agents::kinds::all().map(|k| k.name).collect::<Vec<_>>(), ["omp", "claude", "codex", "pi", "opencode"]);
    assert!(adapter::has_hook("omp") && !adapter::has_hook("pi"));
    assert!(adapter::ready("omp") && !["claude", "codex", "pi", "opencode"].iter().any(|k| adapter::ready(k)));
}

#[test]
fn the_extension_is_written_per_launch_with_the_hook_and_touches_no_omp_config() {
    let w = world();
    let dir = w.base.join("hooks");
    std::fs::create_dir_all(&dir).unwrap();
    let omp_home = w.base.join("pi");
    std::fs::create_dir_all(&omp_home).unwrap();
    let before: Vec<_> = std::fs::read_dir(&omp_home).unwrap().map(|e| e.unwrap().file_name()).collect();
    let h = |role: &str, round: i64| adapter::Hook { shim: "C:\\bin\\tern-wingman.exe".into(), id: "7".into(), role: role.into(), token: "s3cret".into(), round, dir: dir.clone() };
    let a = adapter::hook_args("omp", &h("agent", 0)).unwrap().unwrap();
    assert_eq!(a[0], "-e");
    let ts = read(Path::new(&a[1]));
    assert!(ts.contains(r#"const cmd = ["C:\\bin\\tern-wingman.exe","turn-ended","--id","7","--role","agent","--token","s3cret"];"#), "{ts}");
    assert!(ts.contains(r#"pi.on("agent_end""#) && ts.contains("willContinue"), "{ts}");
    let r = adapter::hook_args("omp", &h("reviewer", 2)).unwrap().unwrap();
    assert_ne!(r[1], a[1]); // a file for each role
    assert!(read(Path::new(&r[1])).contains(r#""--role","reviewer","--token","s3cret","--round","2""#));
    assert!(adapter::hook_args("pi", &h("agent", 0)).unwrap().is_none());
    let after: Vec<_> = std::fs::read_dir(&omp_home).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(before, after, "omp's own folder was written to");
}

#[test]
fn a_session_is_found_by_its_id_under_omps_sessions_and_only_by_the_whole_id() {
    let w = world();
    let (a, b) = (adapter::new_session("omp").unwrap(), adapter::new_session("omp").unwrap());
    let folder = w.base.join("pi").join("sessions").join("--C--w--");
    std::fs::create_dir_all(&folder).unwrap();
    for id in [&a, &b] { header(&folder.join(format!("2026-07-21T05-27-57-079Z_{id}.jsonl")), id); }
    let cwd = w.base.join("work");
    assert_eq!(adapter::transcript("omp", &a, &cwd).unwrap().file_name().unwrap().to_string_lossy(), format!("2026-07-21T05-27-57-079Z_{a}.jsonl"));
    assert!(adapter::transcript("omp", &a[..8], &cwd).is_none(), "a prefix is no id");
    assert!(adapter::transcript("omp", "", &cwd).is_none() && adapter::transcript("omp", "..", &cwd).is_none());
    assert!(adapter::transcript("pi", &a, &cwd).is_none());
}

#[test]
fn the_outcome_of_a_session_file_is_read_from_its_last_message() {
    let w = world();
    let f = new_file(&w, "s.jsonl");
    header(&f, "x");
    prompt(&f, 1000, "Go.");
    reply(&f, 2000, "toolUse", "Looking.", json!({}));
    let t = turn(&f);
    assert!(t.pending && !t.finished, "{t:?}");
    tool_result(&f, 3000);
    assert!(turn(&f).pending);
    reply(&f, 4000, "stop", " Done. ", json!({}));
    let t = turn(&f);
    assert_eq!((t.finished, t.pending, t.stop.as_str(), t.said.as_str(), t.error.as_str(), t.id.as_str()), (true, false, "stop", "Done.", "", "a4000"));
    assert_eq!((t.began, t.model.as_str()), (1000, "m"));
    assert_eq!(t.usage.unwrap().inp, 105.0);
    prompt(&f, 5000, "More.");
    reply(&f, 6000, "aborted", "", json!({ "errorMessage": "Interrupted by user" }));
    let t = turn(&f);
    assert!(t.interrupted && !t.finished && t.error.is_empty(), "{t:?}");
    prompt(&f, 7000, "Again.");
    reply(&f, 8000, "length", "Cut", json!({}));
    let t = turn(&f);
    assert!(t.finished && t.stop == "length", "{t:?}");
    // a trailing line that is no message (omp's own bookkeeping) does not change the end
    line(&f, json!({ "type": "custom", "customType": "tool_execution_start", "data": {} }));
    assert_eq!(turn(&f).id, "a8000");
}

#[test]
fn an_unfinished_turn_with_a_tool_in_flight_or_aborted_marks_the_side_effect_unknown() {
    let w = world();
    let f = new_file(&w, "side.jsonl");
    header(&f, "x");
    prompt(&f, 1000, "Go.");
    assert!(!turn(&f).side_effect_unknown, "a prompt with no assistant turn yet has no tool side effect");
    reply(&f, 2000, "toolUse", "Looking.", json!({}));
    assert!(turn(&f).side_effect_unknown, "toolUse is a tool call whose result is not saved");
    tool_result(&f, 3000);
    assert!(!turn(&f).side_effect_unknown, "a normal completed tool result is known");
    line(&f, json!({ "type": "message", "id": "t4000", "timestamp": iso(4000), "message": { "role": "toolResult", "isError": true, "content": [{ "type": "text", "text": "[aborted]" }] } }));
    assert!(turn(&f).side_effect_unknown, "an aborted tool result may still have had its side effect");
    reply(&f, 5000, "aborted", "", json!({}));
    let t = turn(&f);
    assert!(t.interrupted && t.side_effect_unknown, "{t:?}");
    prompt(&f, 6000, "Again.");
    reply(&f, 7000, "stop", "Done.", json!({}));
    assert!(!turn(&f).side_effect_unknown, "a finished turn is not cut off");
    prompt(&f, 8000, "More.");
    reply(&f, 9000, "", "Calling", json!({ "content": [{ "type": "toolCall", "name": "bash" }] }));
    assert!(turn(&f).side_effect_unknown, "a pending assistant message with a tool call is unknown");
}

#[test]
fn a_parallel_tool_batch_with_one_result_saved_is_still_unknown_but_an_exit_code_failure_is_known() {
    let w = world();
    let f = new_file(&w, "parallel.jsonl");
    header(&f, "x");
    prompt(&f, 1000, "Go.");
    reply(&f, 2000, "toolUse", "Calling two.", json!({ "content": [
        { "type": "text", "text": "Calling two." },
        { "type": "toolCall", "id": "c1", "name": "read", "arguments": {} },
        { "type": "toolCall", "id": "c2", "name": "bash", "arguments": { "command": "printf x >> marker; sleep 600" } }
    ] }));
    assert!(turn(&f).side_effect_unknown, "two calls with no result are in flight");
    line(&f, json!({ "type": "message", "id": "t3", "timestamp": iso(3000), "message": { "role": "toolResult", "toolCallId": "c1", "toolName": "read", "content": [{ "type": "text", "text": "ok" }] } }));
    assert!(turn(&f).side_effect_unknown, "the second call is still without a result");
    line(&f, json!({ "type": "custom", "customType": "session_activation" }));
    assert!(turn(&f).side_effect_unknown, "a restart after the first result leaves the second call unfinished");
    line(&f, json!({ "type": "message", "id": "t3b", "timestamp": iso(3100), "message": { "role": "toolResult", "toolCallId": "c2", "toolName": "bash", "content": [{ "type": "text", "text": "ok" }] } }));
    assert!(!turn(&f).side_effect_unknown, "both results saved: the batch completed");
    prompt(&f, 4000, "Next.");
    reply(&f, 5000, "toolUse", "Calling.", json!({ "content": [
        { "type": "text", "text": "Calling." }, { "type": "toolCall", "id": "c3", "name": "bash", "arguments": {} }
    ] }));
    line(&f, json!({ "type": "message", "id": "t6", "timestamp": iso(6000), "message": { "role": "toolResult", "toolCallId": "c3", "isError": true, "content": [{ "type": "text", "text": "[exit code 1]\nno such file" }] } }));
    assert!(!turn(&f).side_effect_unknown, "a command that ran and exited 1 is a finished result, not an unknown side effect");
    line(&f, json!({ "type": "custom", "customType": "session_activation" }));
    assert!(!turn(&f).side_effect_unknown, "a restart after an ordinary failed command is safe to continue");
}

#[test]
fn an_error_ending_is_classed_as_one_the_provider_may_mend_or_one_that_needs_the_human() {
    let w = world();
    let case = |name: &str, extra: Value| { let f = new_file(&w, name); header(&f, "x"); prompt(&f, 1000, "Go."); reply(&f, 2000, "error", "", extra); turn(&f) };
    let t = case("a.jsonl", json!({ "errorStatus": "500", "errorMessage": "500 Failed to communicate with the upstream service." }));
    assert!(!t.error.is_empty() && !t.finished && t.passing && !t.auth, "{t:?}");
    let t = case("b.jsonl", json!({ "errorStatus": 401, "errorMessage": "401 Unauthorized: invalid api key" }));
    assert!(t.auth && !t.passing, "{t:?}");
    let t = case("c.jsonl", json!({ "errorStatus": "400", "errorMessage": "400 context length exceeded" }));
    assert!(!t.auth && !t.passing && !t.error.is_empty(), "{t:?}");
    let t = case("d.jsonl", json!({}));
    assert_eq!(t.error, "error");
}

#[test]
fn tokens_are_counted_on_from_where_the_last_count_stopped() {
    let w = world();
    let f = new_file(&w, "t.jsonl");
    header(&f, "x");
    prompt(&f, 1000, "Go.");
    reply(&f, 2000, "stop", "a", json!({}));
    let one = read_tokens::tokens("omp", &f, &Value::Null).unwrap();
    assert_eq!(one.f("n"), 115.0);
    prompt(&f, 3000, "More.");
    reply(&f, 4000, "stop", "b", json!({}));
    let two = read_tokens::tokens("omp", &f, &one).unwrap();
    assert_eq!(two.f("n"), 230.0);
    assert_eq!(read_tokens::tokens("omp", &f, &two).unwrap().f("n"), 230.0); // nothing new, nothing added
    assert!(tw_flow::limits::spent::can_count("omp"));
}

/// The hook reports a turn once or twice (omp gives duplicate and late `agent_end` events); the task is finished by it once.
#[test]
fn a_turn_that_is_reported_twice_or_again_later_is_handled_once() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = tw_flow::actions::filing::add(&w.root, "Interview the human", tw_flow::actions::filing::AddOpts { research: Some(true), ..Default::default() }).unwrap().t("id");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    tw_flow::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
    let f = new_file(&w, "conversation.jsonl");
    header(&f, "s1");
    prompt(&f, tw_flow::clock::now() - 60000, "Go on.");
    reply(&f, tw_flow::clock::now() - 30000, "stop", "Here is what I found.", json!({}));
    let report = || tw_flow::turn::turn_ended(&id, "agent", "tok", 0, &[json!({ "session_id": "s1", "transcript_path": f.display().to_string() }).to_string()]);
    let before = task(&id).i("eventSeq");
    report(); report();
    assert_eq!(task(&id).i("eventSeq"), before + 2); // both are recorded, in order
    let t = settle(&id);
    assert_ne!(t.s("stage"), "working", "{t:?}");
    let msg = t.at("handled").t("msg");
    assert!(msg.starts_with('a'), "{msg}"); // the id of the file's last message
    let (stage, handled_at, said) = (t.t("stage"), t.at("handled").i("at"), t.t("said"));
    assert_eq!(said, "Here is what I found.");
    // the same turn again, long after: nothing is judged anew
    report();
    let t = settle(&id);
    assert_eq!((t.t("stage"), t.at("handled").i("at"), t.at("handled").t("msg")), (stage, handled_at, msg));
}

#[test]
fn a_session_exit_marker_is_read_as_normal_or_signal_and_a_hard_kill_has_none() {
    let w = world();
    let f = new_file(&w, "exit.jsonl");
    prompt(&f, 1000, "go");
    reply(&f, 2000, "toolUse", "", json!({}));
    let t = turn(&f);
    assert!(t.exit.is_empty() && t.pending && !t.finished, "{t:?}");
    line(&f, json!({ "type": "custom", "customType": "session_exit", "reason": "dispose", "kind": "normal" }));
    assert_eq!(turn(&f).exit, "normal");
    line(&f, json!({ "type": "custom", "customType": "session_exit", "reason": "sighup", "kind": "signal" }));
    assert_eq!(turn(&f).exit, "signal");
    // A process that opens the session again starts a new run: the earlier run's exit is no longer this one's.
    line(&f, json!({ "type": "custom", "customType": "session_activation" }));
    assert_eq!(turn(&f).exit, "");
}
#[test]
fn a_task_resumes_its_session_only_while_omps_file_for_that_id_exists() {
    let w = world();
    let id = w.add("Work");
    let session = adapter::new_session("omp").unwrap();
    tw_flow::store::tasks::patch(&id, |t| { t.put("agent", "omp"); t.put("session", session.clone()); }).unwrap();
    assert!(!tw_flow::delegate::resumable(&task(&id)), "no file, no resume");
    let folder = w.base.join("pi").join("sessions").join("--w--");
    std::fs::create_dir_all(&folder).unwrap();
    // another task's session does not stand in for it
    std::fs::write(folder.join(format!("2026-07-21T05-27-57-079Z_{}.jsonl", adapter::new_session("omp").unwrap())), "{}\n").unwrap();
    assert!(!tw_flow::delegate::resumable(&task(&id)));
    std::fs::write(folder.join(format!("2026-07-21T05-27-57-079Z_{session}.jsonl")), "{}\n").unwrap();
    assert!(tw_flow::delegate::resumable(&task(&id)));
}
