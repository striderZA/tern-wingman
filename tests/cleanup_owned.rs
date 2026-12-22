//! Clean-up touches only what the board made: a worktree below the home's worktree folder and the branch the task
//! recorded. A task record that names your own worktree is never removed from disk, and the other branches and
//! worktrees of the repo stay whatever clean-up does.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::json::*;

#[test]
fn clean_up_of_a_record_that_names_your_own_worktree_removes_neither_the_folder_nor_the_other_branches() {
    let w = world();
    let id = w.add("one");
    let yours = w.base.join("yours");
    git(&w.root, &["worktree", "add", "-q", "-b", "yours", &yours.display().to_string()]);
    git(&w.root, &["branch", "other"]);
    let t = obj(json!({ "id": id, "stage": "done", "worktree": yours.display().to_string(), "branch": "tw/1-one", "repo": w.root_str() }));
    let c = tw_flow::land::cleanup::cleanup(&t, "always");
    assert!(yours.join("a.txt").exists(), "your worktree is still there: {:?}", c.kept);
    assert!(!c.kept.is_empty(), "and the clean-up says it kept it");
    let branches = git(&w.root, &["branch", "--list", "yours", "other"]);
    assert!(branches.contains("yours") && branches.contains("other"), "{branches}");
}

#[test]
fn clean_up_of_a_done_task_removes_its_own_worktree_and_tw_branch_and_leaves_the_rest() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    git(&w.root, &["branch", "tw-lookalike"]);
    git(&w.root, &["branch", "feat/mine"]);
    w.script(json!({ "worker": [{ "note": "Looked. Nothing to change." }] }));
    let id = w.add("Look");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert!(t.b("cleaned"));
    assert_eq!(git(&w.root, &["branch", "--list", "tw/*"]), "");
    let rest = git(&w.root, &["branch", "--list", "tw-lookalike", "feat/mine"]);
    assert!(rest.contains("tw-lookalike") && rest.contains("feat/mine"), "{rest}");
}

#[test]
fn a_recorded_branch_the_board_did_not_make_is_never_deleted_even_when_merged() {
    let w = world();
    let id = w.add("one");
    git(&w.root, &["branch", "feat/x"]); // merged: at the same commit as main, so `-d` would take it
    git(&w.root, &["branch", "tw/9-stray"]); // in the board's namespace but made by nobody it knows
    for branch in ["feat/x", "tw/9-stray"] {
        let t = obj(json!({ "id": id, "stage": "done", "branch": branch, "repo": w.root_str() }));
        tw_flow::land::cleanup::cleanup(&t, "always");
        assert!(git(&w.root, &["branch", "--list", branch]).contains(branch), "{branch} survived");
    }
    // The branch the board made for a task is its own to delete.
    git(&w.root, &["branch", "tw/1-mine"]);
    let t = obj(json!({ "id": id, "stage": "done", "branch": "tw/1-mine", "ownBranch": true, "repo": w.root_str() }));
    tw_flow::land::cleanup::cleanup(&t, "always");
    assert_eq!(git(&w.root, &["branch", "--list", "tw/1-mine"]), "");
}
