//! Tasks of one repo that start at the same moment (issue #276): a worktree starts from the commit, not from a
//! remote-tracking ref, so git writes no upstream into the repo's shared .git/config.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::json::*;

fn origin_world() -> World { world_with(Opts { repo: true, origin: true, ..Default::default() }) }

#[test]
fn two_tasks_started_together_while_the_config_is_held_both_start_from_the_commit() {
    let w = origin_world();
    // Another git command holds the repo's config (another task's `git push -u`, another start).
    let lock = w.root.join(".git").join("config.lock");
    std::fs::write(&lock, "").unwrap();
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let (a, b) = (w.add("First"), w.add("Second"));
    delegate(&a); delegate(&b);
    let (a, b) = (settle(&a), settle(&b));
    std::fs::remove_file(&lock).unwrap();
    let main = git(&w.root, &["rev-parse", "origin/main"]);
    for t in [&a, &b] {
        assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
        assert!(t.s("from").starts_with("origin/"), "the task still records where it started: {}", t.s("from"));
        assert_eq!(t.s("baseSha"), main);
        assert!(common::worktrees::git(&w.root, &["config", &format!("branch.{}.merge", t.s("branch"))]).is_err(), "no upstream until the push");
    }
    // Each worktree was made from the commit, as git was asked for it.
    for t in [&a, &b] {
        assert_eq!(git(std::path::Path::new(t.s("worktree")), &["rev-parse", "HEAD"]), main);
    }
}
