//! Where a task's worktree starts (`workspace.from`): origin's main (`main`, the default with an origin: never your
//! checkout's unpushed commits), your checkout's commit (`here`, which is also what `main` means with no origin), each
//! read when the task starts.
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use tw_flow::json::*;
use tw_flow::store::settings::change::set_value;
use tw_flow::store::settings::lookup::Scope;

fn from(v: &str) { set_value("workspace.from", &json!(v), &Scope::you()).unwrap(); }
fn started(w: &World, title: &str) -> Obj { w.script(json!({ "worker": [{ "status": "working" }] })); let id = w.add(title); delegate(&id); settle(&id) }

fn head(dir: &Path) -> String { git(dir, &["rev-parse", "HEAD"]) }
/// A commit of your own in your checkout, not pushed anywhere: the commit's sha.
fn local_commit(w: &World, file: &str) -> String {
    std::fs::write(w.root.join(file), "local\n").unwrap();
    git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", &format!("local: {file}")]);
    head(&w.root)
}

#[test]
fn main_starts_from_origins_main_and_never_from_your_unpushed_commit() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let local = local_commit(&w, "mine.txt");
    from("main");
    let t = started(&w, "From main");
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    let tree = Path::new(t.s("worktree"));
    let origin_main = git(&w.base.join("origin.git"), &["rev-parse", "main"]);
    assert_eq!(head(tree), origin_main, "the task starts where origin's main is");
    assert_ne!(head(tree), local);
    assert!(!tree.join("mine.txt").exists(), "your unpushed commit is not in the task");
    assert_eq!(head(&w.root), local, "your checkout stays where it was");
}

#[test]
fn here_starts_from_your_checkouts_commit_even_when_it_is_not_pushed() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let local = local_commit(&w, "mine.txt");
    from("here");
    let t = started(&w, "From here");
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    let tree = Path::new(t.s("worktree"));
    assert_eq!(head(tree), local);
    assert_eq!(read(&tree.join("mine.txt")), "local\n");
}

#[test]
fn with_no_origin_main_means_your_checkouts_commit() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let local = local_commit(&w, "mine.txt");
    let t = started(&w, "No origin");
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    let tree = Path::new(t.s("worktree"));
    assert_eq!(head(tree), local, "with no remote the task starts from your checkout");
    assert_eq!(read(&tree.join("mine.txt")), "local\n");
}

#[test]
fn a_start_that_failed_after_its_worktree_was_made_is_continued_on_the_same_worktree_with_its_whole_record() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.when": "never", "workspace.setup": "echo ready > .setup-ran" }), ..Default::default() });
    w.patch(|st| st["workspaceCreateFails"] = json!(true));
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Retry after a failed start");
    delegate(&id);
    let failed = settle(&id);
    assert_eq!(failed.s("stage"), "failed");
    let tree = Path::new(failed.s("worktree")).to_path_buf();
    assert!(tree.exists(), "the worktree made before Tern refused is recorded, so the retry can use it");
    assert_eq!(failed.s("branch"), "tw/1-retry-after-a-failed-start");
    assert!(!tree.join(".setup-ran").exists(), "the setup has not run before the workspace exists");
    w.patch(|st| st["workspaceCreateFails"] = json!(false));
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    assert_eq!(t.s("branch"), "tw/1-retry-after-a-failed-start", "the same branch, not a -2 one");
    assert_eq!(t.s("worktree"), tree.display().to_string());
    assert!(t.b("ownBranch"), "the task still owns its branch, so a clean up removes it");
    assert_eq!(t.s("from"), "origin/HEAD", "what a clean start records");
    assert!(tree.join(".setup-ran").exists(), "the repo's setup runs on the retried start");
    assert_eq!(git(&w.root, &["worktree", "list", "--porcelain"]).matches("\nworktree ").count(), 1, "one worktree of the task, none more");
}
