//! A stop ends nothing it cannot tell is the task's, keeps the agent for a reply, and names what still runs. Tern does
//! not say what runs in a pane (`pane.process` is unsupported), so the board cannot end what the agent launched in its
//! terminal, nor sort what runs from its worktree or temporary folder: each is named for you to end, never ended. Your
//! own checkout and your other panes are never named as the task's, nor ended.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::process::{Child, Stdio};
use tw_flow::json::*;
/// How long a process the test starts lives. It must outlast the test: a loaded machine can stretch a test past a minute.
const LIVES: u64 = 600;
/// What a stop says of its agent's terminal when Tern does not say what runs in it.
const TERMINAL: &str = "Still running, end it yourself: what runs in its agent's terminal, as Tern does not say what runs in its agent's terminal.";
/// The same, where processes in its folders are named after it.
const TERMINAL_LEAD: &str = "Still running, end it yourself: what runs in its agent's terminal, as Tern does not say what runs in its agent's terminal; ";

/// A task whose agent is at work, with its pane's flags set (`child`, `helper`, `tool`).
fn working(w: &World, flags: Value) -> Obj {
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Long check");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    w.patch(|s| { let p = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == t.at("link").s("pane")).unwrap(); for (k, v) in flags.as_object().unwrap() { p[k] = v.clone(); } });
    t
}
fn killed(w: &World) -> Vec<i64> { w.state().arr("killed").iter().filter_map(|v| v.as_i64()).collect() }
/// A sleeping process the test started. It is killed when the test ends, also when an assertion fails part way: a failing
/// test leaves none running.
struct Sleeper(Child);
impl std::ops::Deref for Sleeper { type Target = Child; fn deref(&self) -> &Child { &self.0 } }
impl std::ops::DerefMut for Sleeper { fn deref_mut(&mut self) -> &mut Child { &mut self.0 } }
impl Drop for Sleeper { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
fn sleep_in(dir: &std::path::Path, env: &[(&str, &std::path::Path)]) -> Sleeper {
    let mut c = crate::common::sleeper(LIVES);
    c.current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    for (k, v) in env { c.env(k, v); }
    Sleeper(c.spawn().unwrap())
}
/// Named for you to end, as a process in its folders that Tern cannot sort out.
fn left_in_folders(p: &Child) -> String { format!("{} (pid {}), in its folders, not ended as Tern does not say what runs in its agent's terminal", sleep_text(LIVES), p.id()) }

#[test]
fn a_command_the_agent_runs_is_not_ended_when_tern_does_not_say_what_runs_in_its_pane_and_the_agent_is_kept() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = working(&w, json!({ "child": true, "helper": true }));
    let said = tw_flow::actions::talk::stop(t.s("id")).unwrap();
    assert_eq!(said.task.s("stage"), "stopped");
    assert!(killed(&w).is_empty(), "nothing the board cannot tell is the task's is ended: {:?}", killed(&w));
    assert_eq!(said.msg, TERMINAL);
    assert!(w.state().arr("panes").iter().any(|p| p.s("pane_id") == t.at("link").s("pane") && p.at("agent").is_object()), "the agent stays for a reply");
    assert_eq!(tw_flow::actions::talk::stopped(&format!("{}: stopped", t.s("id")), &said.msg), format!("{}: stopped. {TERMINAL}", t.s("id")));
}

#[test]
fn a_dev_server_in_its_pane_is_not_ended_and_the_stop_names_the_terminal_whatever_its_flags() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = working(&w, json!({ "tool": true }));
    let said = tw_flow::actions::talk::stop(t.s("id")).unwrap();
    assert!(killed(&w).is_empty(), "{:?}", killed(&w));
    assert_eq!(said.msg, TERMINAL);
    drop(w);
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = working(&w, json!({ "helper": true }));
    let said = tw_flow::actions::talk::stop(t.s("id")).unwrap();
    assert!(killed(&w).is_empty(), "{:?}", killed(&w));
    assert_eq!(said.msg, TERMINAL);
    assert_eq!(tw_flow::actions::talk::stopped(&format!("{}: stopped", t.s("id")), &said.msg), format!("{}: stopped. {TERMINAL}", t.s("id")));
}

#[test]
fn what_runs_from_its_worktree_or_temporary_folder_is_named_not_ended_and_your_checkout_is_not_named() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = working(&w, json!({}));
    let tmp = tw_flow::temp::made(&t);
    let tree = std::path::PathBuf::from(t.s("worktree"));
    let mut check = sleep_in(&tree, &[]); // a check that left the agent's terminal, in its worktree
    let mut preview = sleep_in(&tmp, &[]); // a preview in its temporary folder
    let mut yours = sleep_in(&w.root, &[]); // yours, in your own checkout
    let mut away = sleep_in(&w.base, &[("TMPDIR", &tmp)]); // started for the task, working elsewhere now
    let said = tw_flow::actions::talk::stop(t.s("id")).unwrap();
    assert!(check.try_wait().unwrap().is_none() && preview.try_wait().unwrap().is_none(), "nothing ended: {}", said.msg);
    assert!(said.msg.starts_with(TERMINAL_LEAD), "{}", said.msg);
    assert!(said.msg.contains(&left_in_folders(&check)) && said.msg.contains(&left_in_folders(&preview)), "{}", said.msg);
    assert!(!said.msg.contains("Ended what it started"), "{}", said.msg);
    assert!(yours.try_wait().unwrap().is_none() && !said.msg.contains(&format!("pid {})", yours.id())), "{}", said.msg);
    assert!(away.try_wait().unwrap().is_none() && !said.msg.contains(&format!("pid {})", away.id())), "started elsewhere is not named while Tern does not say what runs in its panes: {}", said.msg);
}

#[test]
fn where_tern_cannot_list_its_panes_a_process_in_its_worktree_is_named_not_ended() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = working(&w, json!({ "child": true }));
    let mut shell = sleep_in(std::path::Path::new(t.s("worktree")), &[]); // could be your own shell in another of its panes
    w.patch(|s| s["paneListFails"] = json!(true));
    let said = tw_flow::actions::talk::stop(t.s("id")).unwrap();
    assert!(shell.try_wait().unwrap().is_none(), "not ended: {}", said.msg);
    assert!(said.msg.starts_with(TERMINAL_LEAD), "{}", said.msg);
    assert!(said.msg.contains(&left_in_folders(&shell)), "{}", said.msg);
    let _ = shell.kill(); let _ = shell.wait();
    drop(w);
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = working(&w, json!({ "child": true }));
    let mut check = sleep_in(std::path::Path::new(t.s("worktree")), &[]);
    w.patch(|s| s["processInfoFails"] = json!(true));
    let said = tw_flow::actions::talk::stop(t.s("id")).unwrap();
    assert!(check.try_wait().unwrap().is_none() && killed(&w).is_empty(), "nothing ended: {}", said.msg);
    assert!(said.msg.starts_with(TERMINAL_LEAD), "{}", said.msg);
    assert!(said.msg.contains(&left_in_folders(&check)), "{}", said.msg);
    let _ = check.kill(); let _ = check.wait();
}

#[test]
fn what_still_runs_is_named_every_one_and_what_was_ended_is_cut_short() {
    let names = |a: i32, b: i32| (a..=b).map(|p| format!("x (pid {p})")).collect::<Vec<_>>();
    let e = tw_flow::leftovers::ends::Ended { ended: names(1, 8), left: names(101, 108) };
    let s = e.said();
    assert!(s.starts_with("Ended what it started: x (pid 1), x (pid 2), x (pid 3), x (pid 4), x (pid 5), and 3 more."), "{s}");
    assert!((101..=108).all(|p| s.contains(&format!("x (pid {p})"))), "{s}");
}

#[test]
fn what_runs_in_your_own_pane_of_its_space_is_never_ended_also_when_tern_cannot_be_asked_about_it() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let t = working(&w, json!({ "child": true }));
    let tree = std::path::PathBuf::from(t.s("worktree"));
    // a pane you split off in its space, whose shell (this test's process) runs a command in the worktree
    let mine = tw_flow::tern::Tern::new(None).pane_split(t.at("link").s("pane"), t.s("worktree"), "right", &[]).unwrap().at("pane").t("pane_id");
    w.patch(|s| { let p = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == mine).unwrap(); p["shell"] = json!(std::process::id()); });
    let mut yours = sleep_in(&tree, &[]);
    w.patch(|s| s["paneGetFails"] = json!(true)); // Tern cannot say whether that pane is still there
    let said = tw_flow::actions::talk::stop(t.s("id")).unwrap();
    assert!(yours.try_wait().unwrap().is_none(), "{}", said.msg);
    assert!(!said.msg.contains("Ended what it started"), "{}", said.msg);
    assert!(killed(&w).is_empty(), "{:?}", killed(&w));
    // and when Tern cannot say what runs in that pane either: still never ended, named as left
    w.patch(|s| { let p = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == mine).unwrap(); p["infoFails"] = json!(true); });
    let said = tw_flow::actions::talk::stop(t.s("id")).unwrap();
    assert!(yours.try_wait().unwrap().is_none(), "{}", said.msg);
    assert!(said.msg.contains(&left_in_folders(&yours)), "{}", said.msg);
    let _ = yours.kill(); let _ = yours.wait();
}
