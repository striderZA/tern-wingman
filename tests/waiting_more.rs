//! More of an agent that waits for the human: a research task's rules, interim report and note that end nothing, a
//! review stopped by the agent saying it waits, and when a saved conversation's last turn began, for every program.
//! Its own agent or reviewer cannot mark its task done, failed or idle (HP-133): its turn's end is the finish.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tw_flow::json::*;

fn line(file: &Path, o: Value) { use std::io::Write; let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap(); writeln!(f, "{o}").unwrap(); }
fn iso(at: i64) -> String { tw_flow::clock::iso(at) }
fn prompt(file: &Path, at: i64, text: &str) { line(file, json!({ "type": "user", "uuid": format!("u{at}"), "timestamp": iso(at), "message": { "role": "user", "content": text } })); }
fn says(file: &Path, at: i64, text: &str) { line(file, json!({ "type": "assistant", "uuid": format!("a{at}"), "timestamp": iso(at), "message": { "id": format!("msg_{at}"), "role": "assistant", "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] } })); }
fn pane(w: &World, id: &str, status: &str, complete: bool) {
    let p = task(id).at("link").t("pane");
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!(status); x["agent"]["seq"] = json!(seq); if complete { x["agent"]["completion"] = json!(seq); } } } });
    on_pane(w, &p);
}
fn reported(id: &str, file: &Path) { tw_flow::turn::turn_ended(id, "agent", "tok", 0, &[json!({ "session_id": "s1", "transcript_path": file.display().to_string() }).to_string()]); }
fn ask(id: &str, msg: &str) { tw_flow::actions::filing::report(id, tw_flow::actions::filing::Report { state: "blocked".into(), kind: "question".into(), msg: msg.into(), own: "agent", ..Default::default() }).unwrap(); }
fn say(id: &str, state: &str, own: &'static str) -> Result<tw_flow::store::tasks::Task, String> { tw_flow::actions::filing::report(id, tw_flow::actions::filing::Report { state: state.into(), msg: "all done".into(), own, ..Default::default() }).map_err(|e| e.msg) }
fn reviewers(w: &World) -> usize { let r = regex::Regex::new(r"-r(-\d+)?$").unwrap(); w.state().arr("panes").iter().filter(|p| r.is_match(p.at("agent").s("name"))).count() }
fn at_work(w: &World, research: bool) -> (String, PathBuf) {
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = tw_flow::actions::filing::add(&w.root, "Interview the human", tw_flow::actions::filing::AddOpts { research: Some(research), ..Default::default() }).unwrap().t("id");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    tw_flow::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
    let file = w.base.join("conversation.jsonl");
    prompt(&file, tw_flow::clock::now() - 60000, "Go on.");
    (id, file)
}


/// The review runner waits for its verdict in the test's own thread: the agent's "I wait" comes from another thread,
/// the moment the review has its reviewer, as the agent's own command would.
#[test]
fn a_review_that_is_running_when_the_agent_says_it_waits_is_stopped_and_sends_nothing_back() {
    let w = world();
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }], "reviewer": [{ "status": "working" }] }));
    let id = w.add("Work");
    delegate(&id);
    let asker = { let id = id.clone(); std::thread::spawn(move || {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while std::time::Instant::now() < end { if let Some(t) = tw_flow::store::tasks::get(&id) { if t.s("stage") == "reviewing" && t.at("link").at("reviewer").b("pane") { ask(&id, "Should the old file go?"); return true; } } std::thread::sleep(std::time::Duration::from_millis(5)); }
        false
    }) };
    settle(&id);
    assert!(asker.join().unwrap(), "the review never started");
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("kind"), t.s("msg")), ("asks", "question", "Should the old file go?"), "{}", t.at("failure"));
    assert!(t.at("link").at("reviewer").is_null());
    assert_eq!((t.arr("reviews").len(), t.i("reviewRounds")), (0, 0));
    assert_eq!(prompts(&w, t.at("link").s("pane")).len(), 1); // no failed round went to the agent
}


#[test]
fn its_own_agent_cannot_mark_its_task_done_failed_or_idle_and_nothing_changes() {
    let w = world();
    let (id, _) = at_work(&w, false);
    for state in ["done", "error", "idle"] {
        let e = say(&id, state, "agent").unwrap_err();
        assert!(e.contains(&format!("{id} is your own task, so you cannot mark it {state}")), "{e}");
        assert!(e.contains("Your task finishes when you end your turn; the board then checks, reviews and merges it"), "{e}");
        let t = task(&id);
        assert_eq!((t.s("stage"), t.s("msg")), ("working", ""), "{state}");
        assert!(t.at("tidy").is_null());
    }
}

#[test]
fn its_reviewer_cannot_mark_it_done_either() {
    let w = world();
    let (id, _) = at_work(&w, false);
    for state in ["done", "error", "idle"] {
        let e = say(&id, state, "reviewer").unwrap_err();
        assert!(e.contains(&format!("{id} is the task you review, so you cannot mark it {state}")), "{e}");
        assert!(e.contains("Your review finishes when you end your turn"), "{e}");
        assert_eq!(task(&id).s("stage"), "working", "{state}");
    }
}

#[test]
fn its_own_agent_still_says_it_waits_and_the_human_still_marks_it_done() {
    let w = world();
    let (id, _) = at_work(&w, false);
    let t = tw_flow::actions::filing::report(&id, tw_flow::actions::filing::Report { state: "blocked".into(), kind: "auth".into(), msg: "Need a GitHub login".into(), own: "agent", ..Default::default() }).unwrap();
    assert_eq!((t.s("stage"), t.s("kind"), t.s("msg")), ("asks", "auth", "Need a GitHub login"));
    assert!(t.b("selfBlocked"));
    // The human (or the Coordinator on their word): done, with nothing merged.
    let t = say(&id, "done", "").unwrap();
    assert_eq!(t.s("stage"), "done");
}
