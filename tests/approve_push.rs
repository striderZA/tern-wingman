//! Approving a task with an origin and no pull request lands on the remote's main by a push and verifies the commit
//! there; `workspace.from here` stays local-only, and a push failure or wrong remote commit is surfaced without a
//! second merge on retry.
use crate::common;
use common::*;
use serde_json::json;
use std::path::PathBuf;
use tw_flow::actions::finish_line;
use tw_flow::json::*;

fn bare(w: &World) -> PathBuf { w.base.join("origin.git") }
fn origin(w: &World, b: &str) -> String { git(&bare(w), &["rev-parse", &format!("refs/heads/{b}")]) }
fn work() -> Value { json!({ "files": { "f.txt": "f\n" }, "commit": "feat: f", "note": "Did f." }) }
fn approved(id: &str) -> Obj { finish_line::approve(id, None, false).unwrap(); settle(id) }
fn hook(dir: &std::path::Path, name: &str, body: &str) {
    let f = dir.join("hooks").join(name);
    std::fs::write(&f, format!("#!/bin/sh\n{body}")).unwrap();
    tw_flow::sys::set_mode(&f, 0o755).unwrap();
}
fn world(settings: Value) -> World {
    let mut s = json!({ "review.when": "never", "merge.pr": false });
    for (k, v) in settings.as_object().cloned().unwrap_or_default() { s[k] = v; }
    world_with(Opts { repo: true, origin: true, settings: s, ..Default::default() })
}

#[test]
fn approving_a_task_on_the_remote_main_pushes_the_reviewed_commit_without_a_pull_request() {
    let w = world(json!({}));
    let main0 = origin(&w, "main");
    let root0 = git(&w.root, &["rev-parse", "HEAD"]);
    w.script(json!({ "worker": [work()] }));
    let id = to_approval(&w, "Push main");
    let t = approved(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    let landed = origin(&w, "main");
    assert_ne!(landed, main0, "origin/main moved");
    assert_eq!((t.s("mergeCommit"), t.s("msg")), (landed.as_str(), "Merged into main at origin."));
    assert_eq!(git(&bare(&w), &["show", "main:f.txt"]), "f");
    assert_eq!(git(&w.root, &["rev-parse", "HEAD"]), root0, "the human's checkout was not touched");
    assert!(!w.root.join("f.txt").exists());
    assert_eq!(gh_log(&w), "", "no GitHub was asked");
}

#[test]
fn workspace_from_here_keeps_approval_local_only() {
    let w = world(json!({ "workspace.from": "here" }));
    let main0 = origin(&w, "main");
    let root0 = git(&w.root, &["rev-parse", "HEAD"]);
    w.script(json!({ "worker": [work()] }));
    let id = to_approval(&w, "Stays local");
    let t = approved(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(origin(&w, "main"), main0, "origin/main is untouched");
    assert_ne!(git(&w.root, &["rev-parse", "HEAD"]), root0, "the local branch got the merge");
    assert_eq!(read(&w.root.join("f.txt")), "f\n");
    assert!(t.s("msg").starts_with("Merged into main"));
}

#[test]
fn a_push_that_leaves_the_wrong_commit_at_origin_is_not_done_and_a_retry_lands_once() {
    let w = world(json!({}));
    let main0 = origin(&w, "main");
    w.script(json!({ "worker": [work()] }));
    let id = to_approval(&w, "Wrong remote");
    // The server accepts the push, then moves main back: git reports success but the expected commit is not there.
    hook(&bare(&w), "post-receive", "git update-ref refs/heads/main \"$(git rev-parse refs/heads/main^)\"\n");
    let t = approved(&id);
    assert_eq!(t.s("stage"), "approval", "not done: {t:?}");
    assert!(t.b("mergeFailed"));
    assert!(t.at("failure").s("title").to_lowercase().contains("push"), "{}", t.at("failure"));
    assert_eq!(origin(&w, "main"), main0, "origin/main still has the old commit");
    std::fs::remove_file(bare(&w).join("hooks").join("post-receive")).unwrap();
    let t = approved(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(origin(&w, "main"), t.t("mergeCommit"));
    assert_eq!(git(&bare(&w), &["rev-list", "--count", "main"]), "2", "one task commit, no double merge");
}
