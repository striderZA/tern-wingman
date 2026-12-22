//! Typing in the agent's own terminal re-arms the pipeline (approval revoked, review stale, checked again once you
//! are done with the chat), and the readings that must not: a late `working` of the turn already handled, one from the
//! terminal Tern had before it restarted, one an older version saved, and a task an older version left stuck re-armed.
//! A closing note is handled once.
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use tw_flow::tern::Tern;
use tw_flow::json::*;

fn api(w: &World) -> Tern { Tern::new(Some(w.socket.clone())) }
/// The closing note written now, and stamped a little later than now. The board's clock stands still from here, so
/// nothing it does next (a turn handled, re-armed) is later than the note, however slow the machine.
fn note(t: &Obj, text: Option<&str>, later_ms: u64) {
    let at = tw_flow::clock::now(); tw_flow::clock::set(Some(at));
    let p = tw_flow::flow::task::note_file(t);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    if let Some(text) = text { std::fs::write(&p, text).unwrap(); }
    std::fs::File::options().write(true).open(&p).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(at as u64 + later_ms)).unwrap();
}
/// Tern sees the pane's agent at `status`; `done` also counts a finished turn.
fn herdr_says(w: &World, pane: &str, status: &str, complete: bool, by: i64) {
    w.patch(|s| { let seq = s.i("seq") + by; s["seq"] = json!(seq); for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!(status); p["agent"]["seq"] = json!(seq); if complete { p["agent"]["completion"] = json!(seq); } } } });
}
fn head(t: &Obj) -> String { git(Path::new(t.s("worktree")), &["rev-parse", "HEAD"]) }
/// A turn typed in the agent's own pane that changed the code waits for you to be done with the chat: the quiet time
/// passes, and its one review runs.
fn quiet_passes(w: &World, id: &str) -> Obj {
    let t = task(id);
    assert!(tw_flow::flow::chat::held(&t), "waits for you: {} {}", t.s("stage"), t.at("chat"));
    tw_flow::clock::advance(61_000);
    tw_flow::housekeeping::housekeeping(&w.socket, tw_flow::housekeeping::Force::Yes);
    settle(id)
}

#[test]
fn typing_in_the_agents_own_terminal_re_arms_the_pipeline_then_it_is_checked_again() {
    let w = world();
    let id = to_approval(&w, "Work");
    let t = task(&id);
    let pane = t.at("link").t("pane");
    w.script(json!({ "worker": [{ "files": { "f.txt": "v2\n" }, "commit": "v2", "note": null, "status": "working" }] }));
    api(&w).agent_prompt(&pane, "make it v2").unwrap();
    on_pane(&w, &pane);
    let t = task(&id);
    assert_eq!((t.s("stage"), t.at("review").b("stale"), t.b("requireApproval"), t.b("turnOpen")), ("working", true, true, true));
    assert_eq!(row(&id).s("state"), "working");
    note(&t, Some("Did v2."), 50);
    herdr_says(&w, &pane, "done", true, 1);
    settle(&id);
    let t = quiet_passes(&w, &id);
    assert_eq!((t.s("stage"), t.s("summary"), t.at("review").b("stale")), ("approval", "Did v2.", false));
    assert_eq!(t.s("reviewedHead"), head(&t));
}

#[test]
fn a_closing_note_is_handled_once_its_time_reads_back_the_same_from_the_task_s_file() {
    let w = world();
    let id = to_approval(&w, "Work");
    let pane = task(&id).at("link").t("pane");
    w.script(json!({ "worker": [{ "files": { "f.txt": "v2\n" }, "commit": "v2", "note": null, "status": "working" }] }));
    api(&w).agent_prompt(&pane, "make it v2").unwrap();
    on_pane(&w, &pane);
    // stamped at a time whose last digit a quick reading of the saved task gets wrong (one in nine is; it failed the
    // check on GitHub): 2100-01-01, later than anything the board armed
    let t = task(&id);
    note(&t, Some("Did v2."), 0);
    std::fs::File::options().write(true).open(tw_flow::flow::task::note_file(&t)).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_nanos(4102444800123456700)).unwrap();
    herdr_says(&w, &pane, "done", true, 1);
    let t = settle(&id);
    assert_eq!(t.at("handled").f("note"), tw_flow::flow::task::note_stat(&t).unwrap().0, "the note handled is the note there");
    let armed = t.at("armedAt").clone();
    // later readings of the same rest do not take that note for a new turn
    herdr_says(&w, &pane, "done", false, 1); on_pane(&w, &pane);
    settle(&id);
    let t = quiet_passes(&w, &id);
    assert_eq!((t.s("stage"), t.s("summary"), t.at("review").b("stale"), t.at("armedAt")), ("approval", "Did v2.", false, &armed));
    assert_eq!(t.s("reviewedHead"), head(&t));
}

#[test]
fn a_turn_nobody_saw_start_still_counts_a_new_commit_behind_an_approval_is_checked_again() {
    let w = world();
    let id = to_approval(&w, "Work");
    let t = task(&id);
    let tree = Path::new(t.s("worktree"));
    std::fs::write(tree.join("f.txt"), "sneaky\n").unwrap();
    git(tree, &["commit", "-qam", "sneaky"]);
    note(&t, Some("Changed it again."), 2000);
    herdr_says(&w, t.at("link").s("pane"), "done", true, 2);
    settle(&id);
    let t = quiet_passes(&w, &id);
    assert_eq!((t.s("stage"), t.s("summary")), ("approval", "Changed it again."));
    assert_eq!(t.s("reviewedHead"), head(&t));
}
