//! An agent's turns: approve refusing work that changed after its review, an agent Tern cannot classify, an agent
//! that says it is blocked, a verdict for another commit, a reviewer that touches the tree, and the words Tern's
//! sidebar says of where a task stands.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::json::*;

#[test]
fn approve_refuses_to_merge_work_that_changed_after_its_review_the_finish_line_runs_first() {
    let w = world();
    let id = to_approval(&w, "Work");
    let t = task(&id);
    std::fs::write(std::path::Path::new(t.s("worktree")).join("extra.txt"), "late\n").unwrap(); // dirty tree behind the approval, no Tern event
    tw_flow::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(read(&w.root.join("extra.txt")), "late\n"); // committed, re-reviewed, then merged
}

#[test]
fn an_agent_that_reports_itself_blocked_gets_the_right_kind_and_stopping_after_that_is_not_a_finish() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Needs a token");
    delegate(&id);
    let t = settle(&id);
    tw_flow::actions::filing::report(&id, tw_flow::actions::filing::Report { state: "blocked".into(), kind: "auth".into(), msg: "NPM_TOKEN is missing".into(), own: "agent", ..Default::default() }).unwrap();
    let pane = t.at("link").t("pane");
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!("done"); p["agent"]["seq"] = json!(seq); p["agent"]["completion"] = json!(seq); } } });
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("kind"), t.s("msg")), ("asks", "auth", "NPM_TOKEN is missing"));
    let r = row(&id);
    assert_eq!((r.s("state"), r.s("kind")), ("blocked", "auth"));
}

#[test]
fn review_a_verdict_for_another_commit_is_ignored_a_missing_verdict_is_a_saved_failure_reviewer_edits_are_put_back() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.rounds": 0, "review.timeout": "1s" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }], "reviewer": [{ "verdict": { "meets": true, "findings": [], "text": "Fine.", "commit": "deadbeefdeadbeef" } }] }));
    let id = w.add("Wrong commit");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed");
    assert!(t.at("failure").s("detail").contains("review timed out"), "{}", t.at("failure"));
    assert!(t.at("review").is_null());
    assert_eq!(row(&id).s("state"), "error");
    // ctrl+r sends the error back; this time the reviewer answers properly but also touches the tree (the JS fake's
    // `dirtyTree`: a file of its own in the folder it reviews)
    w.script(json!({ "worker": [{ "note": "Nothing to change." }], "reviewer": [{ "files": { "reviewer-scratch.txt": "the reviewer changed something\n" },
        "verdict": { "meets": true, "text": "Has a real problem.", "findings": [{ "severity": "major", "subject": "f.txt is wrong", "where": "f.txt", "proof": "cat f.txt" }] }, "evidence": { "out.txt": "test output\n" } }] }));
    tw_flow::actions::finish_line::send_error(&id).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(t.at("review").at("pass"), &json!(false));
    assert!(t.s("msg").starts_with("Approve to merge? Review: Fail · 1 major."), "{}", t.s("msg")); // gate "off": a failed review waits for you
    assert_eq!(git(std::path::Path::new(t.s("worktree")), &["status", "--porcelain"]), ""); // what you approve is exactly what the agent committed
    assert!(!tw_flow::flow::task::review_dir(&t).join("verdict.json").exists());
    assert!(tw_flow::store::files::artifacts_dir(&id).join("verdict.json").exists());
    // ctrl+r now hands the findings to the agent
    w.script(json!({ "worker": [{ "files": { "f.txt": "v2\n" }, "commit": "v2", "note": "Fixed it." }] }));
    let said = tw_flow::actions::finish_line::send_review(&id).unwrap().msg;
    assert!(said.contains("review sent"), "{said}");
    let last = prompts(&w, task(&id).at("link").s("pane")).last().cloned().unwrap_or_default();
    assert!(regex::Regex::new(r"(?s)Result: Fail · 1 major\..*Required: fix each of these\.\n- \[major\] f\.txt is wrong \(f\.txt\)\n  Proof: cat f\.txt").unwrap().is_match(&last), "{last}");
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval");
    assert_eq!(t.at("review").at("pass"), &json!(true));
}

