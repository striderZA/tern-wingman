//! Clean-up that is owed: nothing is touched while the task's Tern session cannot be reached, a close Tern did not
//! do is tried again, and a clean-up killed half-way or never started is carried out later.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use std::rc::Rc;
use tw_flow::json::*;
use tw_flow::store::tasks::{update, Change};
use common::peer::{looked, Looked};

/// The fake plugin, with two more ways to fail: `closeFails` (a close the plugin did not do) and `wsGetOk` (it answers this
/// many lookups of a space, then none), `agentGetFails` (an agent lookup that times out) and `tabFails` (no tab opens).
fn flaky(w: &World) -> Rc<Looked> {
    let peer = w.peer.clone();
    let timeout = || Some(tw_flow::tern::cli::err("timeout", "timed out"));
    looked(&w.peer, None, Some(Box::new(move |op, req| {
        let ws_known = peer.st.borrow().arr("workspaces").iter().any(|x| x.s("workspace_id") == req.s("workspace_id"));
        if op == "workspace.close" && ws_known && peer.st.borrow().b("closeFails") { return timeout(); }
        if op == "workspace.get" && ws_known && peer.st.borrow().has("wsGetOk") {
            let n = peer.st.borrow().i("wsGetOk");
            peer.st.borrow_mut()["wsGetOk"] = json!(n - 1);
            if n <= 0 { return timeout(); }
        }
        if op == "agent.get" && peer.st.borrow().b("agentGetFails") { return timeout(); }
        if op == "tab.create" && peer.st.borrow().b("tabFails") { return timeout(); }
        None
    })))
}
fn open(w: &World, t: &Obj) -> bool { w.state().arr("workspaces").iter().any(|x| x.s("workspace_id") == t.at("link").s("workspace")) }
fn kept(t: &Obj) -> String { t.arr("kept").first().map(text).unwrap_or_default() }
/// One housekeeping pass, as the keeper or any hook runs it, and the clean-ups it starts for this task.
fn pass(w: &World, id: &str) -> usize {
    let _ = std::fs::remove_dir_all(tw_flow::store::files::data_dir().join("stamps"));
    tw_flow::runner::JOBS.with(|j| j.borrow_mut().clear());
    tw_flow::housekeeping::housekeeping(&w.socket, tw_flow::housekeeping::Force::Yes);
    let jobs: Vec<(String, String, Vec<String>)> = tw_flow::runner::JOBS.with(|j| std::mem::take(&mut *j.borrow_mut())).into_iter().filter(|(job, i, _)| job == "cleanup" && i == id).collect();
    for (_, _, extra) in &jobs { tw_flow::land::cleanup_job(id, if extra.iter().any(|e| e == "--merged") { "merged" } else { "always" }); }
    jobs.len()
}
fn ready(w: &World, n: i64) -> Obj {
    w.script(json!({ "worker": [{ "files": { format!("k{n}.txt"): "x\n" }, "commit": format!("k{n}"), "note": "Did it." }] }));
    let id = w.add(&format!("Task {n}"));
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    t
}
fn put(id: &str, f: impl FnOnce(&mut Obj)) { update(id, |t| { f(t); Ok(Change::Write) }).unwrap(); }
fn cleanup_setting(on: bool) { tw_flow::store::settings::change::set_value("workspace.cleanup", &json!(on), &tw_flow::store::settings::lookup::Scope::you()).unwrap(); }
fn agent_pane(w: &World, space: &str, f: impl FnOnce(&mut Value)) { w.patch(|s| { let p = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("workspace_id") == space && p.at("agent").is_object()).unwrap(); f(p); }); }

#[test]
fn clean_up_touches_nothing_while_the_tasks_herdr_session_cannot_be_reached_and_a_close_herdr_did_not_do_is_tried_again() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    flaky(&w);
    // merged on GitHub, say, while the task's Tern session is down: its agent may be working there, so nothing goes
    let t = ready(&w, 1);
    let id = t.t("id");
    let gone = w.base.join("gone.sock").display().to_string();
    put(&id, |c| { c.put("stage", "done"); c.obj_mut("link").put("socket", gone); });
    tw_flow::land::cleanup_job(&id, "always");
    let c = task(&id);
    assert!(kept(&c).contains("cannot be reached"), "{} {:?}", kept(&c), c.at("kept"));
    assert!(c.b("tidy") && c.at("link").b("pane"));
    assert!(Path::new(t.s("worktree")).exists());
    assert!(!git(&w.root, &["branch", "--list", t.s("branch")]).is_empty());
    assert_eq!(pass(&w, &id), 0, "not from this session");
    let sock = w.socket.clone();
    put(&id, |c| { c.obj_mut("link").put("socket", sock); }); // it is back
    assert_eq!(pass(&w, &id), 1);
    let c = task(&id);
    assert!(c.b("cleaned") && !c.b("tidy")); assert!(!Path::new(t.s("worktree")).exists()); assert_eq!(w.state().arr("workspaces").len(), 0);
    // unsaved files are kept and the space is to be closed, but Tern times out: tried again until it is closed
    let t = ready(&w, 2);
    let id = t.t("id");
    std::fs::write(Path::new(t.s("worktree")).join("unsaved.txt"), "x\n").unwrap();
    w.patch(|s| s["closeFails"] = json!(true));
    tw_flow::actions::filing::report(&id, tw_flow::actions::filing::Report { state: "done".into(), ..Default::default() }).unwrap();
    let c = settle(&id);
    assert!(kept(&c).contains("uncommitted changes"), "{}", kept(&c)); assert!(open(&w, &c) && c.b("tidy"));
    w.patch(|s| s["closeFails"] = json!(false));
    assert_eq!(pass(&w, &id), 1);
    let c = task(&id);
    assert!(kept(&c).contains("uncommitted changes")); assert!(!c.b("tidy")); assert!(Path::new(t.s("worktree")).join("unsaved.txt").exists());
    assert_eq!(w.state().arr("workspaces").len(), 0, "the task's space");
}

#[test]
fn a_clean_up_that_was_killed_half_way_or_never_started_is_owed_from_the_moment_the_task_is_done_and_is_carried_out_later() {
    // the teardown copies the task as it stands while clean-up runs: the note that it is owed must already be there
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), repo_settings: Some(json!({ "workspace.teardown": "cp \"$TERN_WINGMAN_HOME/data/tasks/proj/1/task.json\" \"$TERN_WINGMAN_HOME/data/during.json\"" })), ..Default::default() });
    let id = to_approval(&w, "Work");
    tw_flow::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure")); assert!(t.b("cleaned") && !t.b("tidy"));
    let during: Value = serde_json::from_str(&read(&tw_flow::store::files::data_dir().join("during.json"))).unwrap();
    assert_eq!(during.s("stage"), "done"); assert_eq!(during.at("tidy").s("deleteBranch"), "always"); assert!(during.at("tidy").b("tip"));
    // the merge worker dies during teardown: the task is done, its space is open, its runner marker is a dead process
    w.script(json!({ "worker": [{ "files": { "z.txt": "z\n" }, "commit": "z", "note": "Did z." }] }));
    let z = w.add("Killed");
    delegate(&z);
    let t = settle(&z);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    put(&z, |c| { c.put("stage", "done"); let m = tw_flow::land::cleanup::tidy_mark(c, "always", ""); c.put("tidy", m.unwrap_or(Value::Null)); c.put("runner", json!({ "pid": (1 << 22) + 77, "started": tw_flow::clock::now(), "job": "land" })); });
    let _ = std::fs::remove_dir_all(tw_flow::store::files::data_dir().join("stamps"));
    tw_flow::runner::JOBS.with(|j| j.borrow_mut().clear());
    tw_flow::housekeeping::housekeeping(&w.socket, tw_flow::housekeeping::Force::Yes);
    let jobs: Vec<(String, String, Vec<String>)> = tw_flow::runner::JOBS.with(|j| std::mem::take(&mut *j.borrow_mut())).into_iter().filter(|(job, i, _)| job == "cleanup" && *i == z).collect();
    assert_eq!(jobs.len(), 1); assert!(jobs[0].2.is_empty());
    tw_flow::land::cleanup_job(&z, "always");
    let c = task(&z);
    assert!(c.b("cleaned") && !c.b("tidy")); assert!(!Path::new(t.s("worktree")).exists()); assert_eq!(w.state().arr("workspaces").len(), 0);
}
