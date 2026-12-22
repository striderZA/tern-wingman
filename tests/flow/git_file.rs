//! A repo whose `.git` is a file (its history kept elsewhere: `--separate-git-dir`, a submodule): its tasks still work
//! in a worktree of their own, and its worktrees still belong to it.
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use tw_flow::json::*;
use tw_flow::store::repos::{can_worktree, primary_root};

/// The world's repo, its history moved out of it: `.git` is then a one-line file pointing there.
fn history_elsewhere(w: &World) -> std::path::PathBuf {
    let hist = w.base.join("hist.git");
    git(&w.root, &["init", "-q", "--separate-git-dir", &hist.display().to_string()]);
    assert!(w.root.join(".git").is_file());
    hist
}

#[test]
fn a_repo_whose_git_is_a_file_gives_its_task_a_worktree() {
    let w = world();
    history_elsewhere(&w);
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Add a greeting");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{t:?}");
    assert!(Path::new(t.s("worktree")).exists() && t.s("worktree") != w.root_str(), "{t:?}");
    assert_eq!(primary_root(Path::new(t.s("worktree"))), w.root, "the worktree belongs to the repo");
}

/// Its git folder kept elsewhere under the name `.git` (`/storage/.git`): the worktree still belongs to the checkout,
/// not to the folder that holds the history.
#[test]
fn history_kept_as_another_folders_git_still_belongs_to_its_checkout() {
    let w = world();
    let storage = w.base.join("storage");
    std::fs::create_dir_all(&storage).unwrap();
    git(&w.root, &["init", "-q", "--separate-git-dir", &storage.join(".git").display().to_string()]);
    tw_flow::store::repos::repo_of(&w.root).unwrap();
    let tree = w.base.join("tree");
    git(&w.root, &["worktree", "add", "-q", "-b", "x", &tree.display().to_string()]);
    assert_eq!(primary_root(&tree), w.root);
}

#[test]
fn a_submodule_is_a_main_checkout_and_its_worktrees_belong_to_it() {
    let w = world();
    let sub = w.base.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    git(&sub, &["init", "-q", "-b", "main"]); git(&sub, &["commit", "-q", "--allow-empty", "-m", "init"]);
    git(&w.root, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", &sub.display().to_string(), "lib"]);
    let lib = w.root.join("lib");
    assert!(lib.join(".git").is_file() && can_worktree(&lib));
    assert_eq!(primary_root(&lib.join("nested")), lib);
    let tree = w.base.join("lib-tree");
    git(&lib, &["worktree", "add", "-q", "-b", "work/x", &tree.display().to_string()]);
    assert_eq!(primary_root(&tree), lib, "its git folder names its checkout, seen or not");
    let id = tw_flow::store::repos::repo_of(&tree).unwrap().0;
    assert_eq!(tw_flow::store::repos::folder_of(&format!("{id}/1")), lib);
}

#[test]
fn a_worktree_of_an_unknown_repo_whose_git_is_a_file_never_has_its_task_work_in_place() {
    // v1 refused to start from such a worktree (herdr's own rule). Tern starts the task in a worktree of its own, from the
    // repo the folder belongs to: what is kept is that the task's work is never done in the folder it was added from.
    let w = world();
    let hand = w.base.join("hand");
    git(&w.root, &["worktree", "add", "-q", "-b", "mine", &hand.display().to_string()]);
    w.script(json!({ "worker": [{ "status": "working", "files": { "hello.txt": "hello" } }] }));
    let id = tw_flow::actions::filing::add(&hand, "Add a greeting", Default::default()).unwrap().t("id");
    delegate(&id);
    let t = settle(&id);
    let tree = std::path::PathBuf::from(t.s("worktree"));
    assert!(t.b("worktree") && tree != hand && tree != w.root, "{} {}", t.s("stage"), t.s("msg"));
    assert!(!hand.join("hello.txt").exists() && !w.root.join("hello.txt").exists(), "the task's work is in its own worktree only");
}
