//! What tests/attempts.rs left of the old suite: the check as a filter keeps the others' worktrees and branches (also
//! one whose only unsaved file is ignored), only the chosen attempt is reviewed, each attempt's tab in the task's one
//! space, and a check changed while the task waits for your pick is run again on the chosen one.
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use tw_flow::json::*;
use tw_flow::store::reviews::review_history;

fn like(text: &str, re: &str) { assert!(regex::Regex::new(re).unwrap().is_match(text), "{re}\n{text}"); }

#[test]
fn the_check_filter_keeps_the_others_worktree_and_branch_and_an_ignored_unsaved_file_keeps_an_attempt() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "review.rounds": 0, "check.command": "grep -q good f.txt", "board.agents": 2 }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "bad\n" }, "commit": "a", "note": "A." }, { "files": { "f.txt": "good\n" }, "commit": "b", "note": "B." }] }));
    let id = w.add("One passes");
    delegate_with(&id, json!({ "attempts.by": 2 }));
    let t = settle_all(&id);
    assert_eq!(t.at("picked").s("letter"), "B", "{}", t.at("failure"));
    let a = kid(&id, "A");
    assert!(Path::new(a.s("worktree")).exists() && !a.at("link").b("pane"), "the other's tab closes, its worktree stays: {a:?}");
    // one whose only such file is ignored, which a plain `git status` does not name, whatever its date, stays too
    // The board makes and removes worktrees only under its own worktrees folder (delegate/worktree.rs).
    let dir = tw_flow::store::files::home_dir().join("worktrees").join("loser");
    git(&w.root, &["worktree", "add", "-q", "-b", "work/9a-x", &dir.display().to_string()]);
    std::fs::write(w.root.join(".git").join("info").join("exclude"), "draft.txt\n").unwrap();
    std::fs::write(dir.join("draft.txt"), "a draft\n").unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::File::options().write(true).open(dir.join("draft.txt")).unwrap().set_modified(old).unwrap();
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
    let task9 = obj(json!({ "id": "proj/9" }));
    let c = obj(json!({ "id": "proj/9a", "letter": "A", "worktree": dir.display().to_string(), "branch": "work/9a-x", "ownBranch": true, "triedAt": tw_flow::clock::now() }));
    let kept = tw_flow::attempts::adopt::discard(&task9, &c);
    assert!(kept.contains("attempt A: files that were never committed"), "{kept}");
    assert_eq!(read(&dir.join("draft.txt")), "a draft\n");
    assert!(!git(&w.root, &["branch", "--list", "work/9a-x"]).is_empty());
    // with nothing but what was committed in it, the attempt goes, whole
    std::fs::remove_file(dir.join("draft.txt")).unwrap();
    assert_eq!(tw_flow::attempts::adopt::discard(&task9, &c), "");
    assert!(!dir.exists() && git(&w.root, &["branch", "--list", "work/9a-x"]).is_empty());
    // removing the task never takes unsaved work with it: the attempt's branch stays beside its worktree
    std::fs::write(Path::new(a.s("worktree")).join("unsaved.txt"), "mine\n").unwrap();
    tw_flow::actions::archive::clear(&id).unwrap();
    like(&git(&w.root, &["branch", "--list", "tw/1a-*"]), r"tw/1a-one-passes");
}

#[test]
fn in_a_best_of_two_only_the_chosen_attempt_is_reviewed_in_full() {
    let w = world_with(Opts { repo: true, settings: json!({ "merge.by": "itself", "merge.pr": false }), ..Default::default() });
    w.script(json!({ "worker": [step(1), step(2)], "picker": [{ "comparison": { "pick": "b", "why": "B is the smallest change." } }] }));
    let id = w.add("Council");
    delegate_with(&id, json!({ "attempts.by": "omp, omp", "attempts.pick": "reviewer" }));
    let t = settle_all(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(review_history(&t).len(), 1, "only the chosen attempt was reviewed in full");
}

#[test]
fn each_attempt_has_a_tab_in_the_tasks_one_space_and_a_check_changed_while_it_waits_is_run_again_on_the_chosen_one() {
    let w = world_with(Opts { repo: true, settings: json!({ "merge.pr": false, "merge.by": "itself", "check.command": "true" }), ..Default::default() });
    w.script(json!({ "worker": [step(1), step(2), step(3)], "picker": [{ "comparison": { "pick": "B", "why": "B handles the empty case.", "attempts": [{ "letter": "A", "note": "Misses the empty case." }, { "letter": "B", "note": "Complete." }] } }] }));
    let id = w.add("Greet");
    delegate_with(&id, json!({ "attempts.by": 3 }));
    settle_all(&id);
    let cs = kids(&id);
    let space = cs[0].at("link").t("workspace");
    let labels: Vec<String> = w.state().arr("tabs").iter().filter(|x| x.s("workspace_id") == space).map(|x| x.t("label")).collect();
    // The default tab of a new task space keeps the Tern default label (no tab-rename API yet): B and C are labelled.
    assert_eq!(labels.iter().filter(|l| l.starts_with("Agent ")).cloned().collect::<Vec<_>>(), vec!["Agent B", "Agent C"], "the Picker's tab closed");
    assert_eq!(labels.len(), 3, "{labels:?}");
    assert_eq!(tw_flow::store::tasks::list(Default::default()).len(), 1, "no task of its own for an attempt");
    let diff = Path::new("1a").join("artifacts").join("diff.txt").to_string_lossy().into_owned();
    assert!(kid(&id, "A").at("diff").s("file").ends_with(&diff), "{}", kid(&id, "A").at("diff"));
    // the check was changed while it waited: the chosen attempt is checked again, with the new command
    tw_flow::store::settings::change::set_value("check.command", &json!("touch \"$TERN_WINGMAN_REPO/.git/checked-again\""), &tw_flow::store::settings::lookup::Scope::task(&task(&id))).unwrap();
    tw_flow::attempts::settle::pick(&id, "C").unwrap();
    assert_eq!(task(&id).at("picked").s("letter"), "C");
    tw_flow::store::settings::change::set_value("merge.by", &json!("you"), &tw_flow::store::settings::lookup::Scope::task(&task(&id))).unwrap();
    let done = settle_all(&id);
    assert_eq!(done.s("stage"), "approval", "{}", done.at("failure"));
    assert_eq!(review_history(&done).len(), 1);
    assert!(w.root.join(".git").join("checked-again").exists(), "the new check ran");
    assert_eq!(task(&id).arr("attempts").len(), 3);
}

#[test]
fn deleting_a_task_done_several_times_closes_its_workspace_and_blames_no_pane_of_its_own() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "review.rounds": 0, "board.agents": 2 }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "a\n" }, "commit": "a", "note": "A." }, { "files": { "f.txt": "b\n" }, "commit": "b", "note": "B." }] }));
    let id = w.add("Delete me");
    delegate_with(&id, json!({ "attempts.by": 2 }));
    settle_all(&id);
    tw_flow::actions::archive::clear(&id).unwrap();
    assert_eq!(w.state().arr("workspaces").len(), 0, "the task's space is closed, not kept for its own attempts' panes");
}
