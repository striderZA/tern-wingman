//! More of a task's life: reconciled with Tern after a gone pane, an exited agent or a missed turn end; a task of
//! another Tern session; a task outside git; a failed setup; a landed task delegated again in a fresh worktree.
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use tw_flow::json::*;


#[test]
fn a_task_outside_git_works_in_place_in_a_plain_herdr_workspace_and_is_simply_done() {
    let w = world_with(Opts { repo: false, ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "notes.md": "x\n" }, "note": "Wrote the notes." }] }));
    let id = w.add("Plain folder");
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("msg")), ("done", "Wrote the notes."));
    assert!(!t.b("worktree"));
    assert_eq!(w.state().arr("workspaces").len(), 0, "done: its space left Tern's sidebar by itself");
    assert!(t.b("cleaned") && !t.at("link").b("workspace"));
    assert_eq!(read(&w.root.join("notes.md")), "x\n");
    tw_flow::actions::archive::clear(&id).unwrap();
    assert!(tw_flow::store::tasks::get(&id).is_none());
}

#[test]
fn setup_runs_before_the_agent_starts_and_a_failed_setup_is_a_saved_failure() {
    let w = world_with(Opts { repo: true, repo_settings: Some(json!({ "workspace.setup": "echo boom >&2; exit 3", "workspace.include": [".env"] })), ..Default::default() });
    std::fs::write(w.root.join(".gitignore"), ".env\n").unwrap(); std::fs::write(w.root.join(".env"), "SECRET=1\n").unwrap();
    git(&w.root, &["add", ".gitignore"]); git(&w.root, &["commit", "-qm", "ignore"]);
    let id = w.add("Setup fails");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed");
    assert_eq!(t.at("failure").s("title"), "Setup failed");
    assert!(t.at("failure").s("detail").contains("boom"), "{}", t.at("failure"));
    assert_eq!(read(&Path::new(t.s("worktree")).join(".env")), "SECRET=1\n", "ignored files named by include were copied");
    assert!(w.pane_of(&t).at("agent").is_null(), "the agent never started");
}

#[test]
fn delegating_a_landed_task_again_starts_a_new_round_in_a_fresh_worktree_never_in_your_checkout() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let id = to_approval(&w, "Work");
    tw_flow::actions::finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done");
    assert!(t.b("cleaned"));
    w.script(json!({ "worker": [{ "status": "working" }] }));
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("branch")), ("working", "tw/1-work"));
    assert!(t.b("worktree") && t.s("worktree") != w.root_str() && Path::new(t.s("worktree")).exists());
    let p = w.pane_of(&t);
    assert_ne!(p.s("cwd"), w.root_str());
    let first = prompts(&w, p.s("pane_id"))[0].clone();
    assert!(first.contains("\n\nWork"), "{first}");
}
