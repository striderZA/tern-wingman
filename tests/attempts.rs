//! A task done several times at once (attempts.by, attempts.pick): one row, a worktree and tab for each attempt, the
//! check as a filter, the reviewer's comparison, your pick (`pick <id> <letter>`, the approve key), and what is kept.
//! omp is the only agent program, so every attempt is omp: the attempts are of the same agent, never a council of kinds.
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use tw_flow::json::*;
use tw_flow::shown::states::{group_of, standing};
use tw_flow::store::reviews::review_history;

#[test]
fn a_best_of_two_omp_attempts_the_reviewer_picks_and_the_task_runs_to_its_merge() {
    let w = world_with(Opts { repo: true, settings: json!({ "merge.by": "itself", "merge.pr": false }), ..Default::default() });
    w.script(json!({ "worker": [step(1), step(2)], "picker": [{ "comparison": { "pick": "b", "why": "B is the smallest change.", "attempts": [{ "letter": "A", "note": "Works, but large." }, { "letter": "B", "note": "Small and right." }] } }] }));
    let id = w.add("Council");
    let d = delegate_with(&id, json!({ "attempts.by": "omp, omp", "attempts.pick": "reviewer" }));
    assert_eq!(d.arr("attempts").iter().map(|a| a.t("agent")).collect::<Vec<_>>(), vec!["omp", "omp"]);
    assert_eq!(kids(&id).iter().map(|c| c.t("agent")).collect::<Vec<_>>(), vec!["omp", "omp"]);
    let t = settle_all(&id);
    assert_eq!(t.at("picked").s("letter"), "B", "{} {} {}", t.s("stage"), t.at("comparison"), t.at("failure"));
    assert_eq!(t.at("picked").s("by"), "reviewer");
    assert_eq!(t.at("comparison").s("why"), "B is the smallest change.");
    assert_eq!(t.at("comparison").at("notes").s("A"), "Works, but large.");
    assert_eq!((t.s("agent"), t.at("settings").s("worker.agent")), ("omp", "omp"));
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(review_history(&t).len(), 1, "only the chosen attempt was reviewed in full");
    assert_eq!(git(&w.root, &["show", "HEAD:f.txt"]), "v2");
    assert_eq!(kids(&id).len(), 0, "done and tidied: the others went with it");
    assert_eq!(git(&w.root, &["branch", "--list", "tw/*"]), "");
}

#[test]
fn one_row_times_three_pick_one_the_panel_and_the_approve_key_keeps_the_selected_one() {
    let w = world_with(Opts { repo: true, settings: json!({ "merge.pr": false, "merge.by": "itself", "check.command": "true" }), ..Default::default() });
    w.script(json!({ "worker": [step(1), step(2), step(3)], "picker": [{ "comparison": { "pick": "B", "why": "B handles the empty case.", "attempts": [{ "letter": "A", "note": "Misses the empty case." }, { "letter": "B", "note": "Complete." }] } }] }));
    let id = w.add("Greet");
    delegate_with(&id, json!({ "attempts.by": 3 }));
    settle_all(&id);
    let listed = tw_flow::shown::states::rows(false).into_iter().find(|r| r.s("id") == id).unwrap();
    assert!(listed.s("msg").starts_with("Pick one of 3"), "the row counts the attempts that passed: {}", listed.s("msg"));
    let r = row(&id);
    assert_eq!(r.s("stage"), "pick", "`merge.by itself` still stops for the choice");
    assert_eq!((group_of(&r), standing(&r)), ("needs you", "pick one".to_string()));
    let cs = kids(&id);
    assert_eq!(cs.iter().map(|c| c.t("branch")).collect::<Vec<_>>(), vec!["tw/1a-greet", "tw/1b-greet", "tw/1c-greet"]);
    assert_eq!(cs.iter().map(|c| read(&Path::new(c.s("worktree")).join("f.txt"))).collect::<Vec<_>>(), vec!["v1\n", "v2\n", "v3\n"]);
    let space = cs[0].at("link").t("workspace");
    assert_eq!(cs.iter().map(|c| c.at("link").t("workspace")).collect::<std::collections::BTreeSet<_>>().len(), 1);
    let labels: Vec<String> = w.state().arr("tabs").iter().filter(|x| x.s("workspace_id") == space).map(|x| x.t("label")).collect();
    assert_eq!(labels.iter().filter(|l| l.starts_with("Agent ")).cloned().collect::<Vec<_>>(), vec!["Agent B", "Agent C"], "the Picker's tab closed");
    assert_eq!(labels.len(), 3, "{labels:?}");
    assert_eq!(tw_flow::store::tasks::list(Default::default()).len(), 1, "no task of its own for an attempt");
    let diff = Path::new("1a").join("artifacts").join("diff.txt").to_string_lossy().into_owned();
    assert!(kid(&id, "A").at("diff").s("file").ends_with(&diff), "{}", kid(&id, "A").at("diff"));
    assert!(tw_flow::actions::finish_line::approve(&id, None, false).unwrap_err().msg.contains("waits for you to pick one of its attempts"));
    assert!(tw_flow::attempts::settle::pick(&id, "E").unwrap_err().msg.contains("has no attempt E. Those that passed: A, B, C"));
    // The approve key keeps the selected attempt: the pick (`pick <id> <letter>`) is the same call.
    tw_flow::store::settings::change::set_value("check.command", &json!("touch \"$TERN_WINGMAN_REPO/.git/checked-again\""), &tw_flow::store::settings::lookup::Scope::task(&task(&id))).unwrap();
    tw_flow::attempts::settle::pick(&id, "C").unwrap();
    let a = kid(&id, "A");
    assert!(Path::new(a.s("worktree")).exists() && !a.at("link").b("pane"), "the others' tabs close, their worktrees stay");
    tw_flow::store::settings::change::set_value("merge.by", &json!("you"), &tw_flow::store::settings::lookup::Scope::task(&task(&id))).unwrap();
    let done = settle_all(&id);
    assert_eq!(done.s("stage"), "approval", "{}", done.at("failure"));
    assert_eq!(review_history(&done).len(), 1);
    assert!(w.root.join(".git").join("checked-again").exists(), "the new check ran");
    assert_eq!(task(&id).arr("attempts").len(), 3);
    assert_eq!((done.s("branch"), done.s("agent")), ("tw/1c-greet", "omp"));
    assert_eq!(done.at("picked").s("letter"), "C");
    assert_eq!(done.at("picked").s("by"), "you");
}

#[test]
fn the_check_filters_one_left_wins_none_left_fails_with_all_kept() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "review.rounds": 0, "check.command": "grep -q good f.txt", "board.agents": 2 }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "f.txt": "bad\n" }, "commit": "a", "note": "A." }, { "files": { "f.txt": "good\n" }, "commit": "b", "note": "B." }] }));
    let id = w.add("One passes");
    delegate_with(&id, json!({ "attempts.by": 2 }));
    let t = settle_all(&id);
    assert_eq!((t.at("picked").t("letter"), t.at("picked").t("by"), t.t("stage")), ("B".into(), "check".into(), "approval".into()), "{}", t.at("failure"));
    assert_eq!(kid(&id, "A").at("failure").s("stage"), "check");
    assert_eq!(t.s("checkedWith"), "grep -q good f.txt");
    let a = kid(&id, "A");
    assert!(Path::new(a.s("worktree")).exists() && !a.at("link").b("pane"), "the other's tab closes, its worktree stays: {a:?}");
    // one whose only unsaved file is ignored, which a plain `git status` does not name, whatever its date, stays too
    let dir = tw_flow::store::files::home_dir().join("worktrees").join("loser");
    git(&w.root, &["worktree", "add", "-q", "-b", "work/9a-x", &dir.display().to_string()]);
    std::fs::write(w.root.join(".git").join("info").join("exclude"), "draft.txt\n").unwrap();
    std::fs::write(dir.join("draft.txt"), "a draft\n").unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::File::options().write(true).open(dir.join("draft.txt")).unwrap().set_modified(old).unwrap();
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
    let task9 = obj(json!({ "id": "proj/9" }));
    let c = obj(json!({ "id": "proj/9a", "letter": "A", "worktree": dir.display().to_string(), "branch": "work/9a-x", "ownBranch": true, "triedAt": tw_flow::clock::now() }));
    let kept_ignored = tw_flow::attempts::adopt::discard(&task9, &c);
    assert!(kept_ignored.contains("attempt A: files that were never committed"), "{kept_ignored}");
    assert_eq!(read(&dir.join("draft.txt")), "a draft\n");
    assert!(!git(&w.root, &["branch", "--list", "work/9a-x"]).is_empty());
    std::fs::remove_file(dir.join("draft.txt")).unwrap();
    assert_eq!(tw_flow::attempts::adopt::discard(&task9, &c), "");
    assert!(!dir.exists() && git(&w.root, &["branch", "--list", "work/9a-x"]).is_empty());
    // removing the task never takes unsaved work with it
    let dir_a = kid(&id, "A").t("worktree");
    std::fs::write(Path::new(&dir_a).join("unsaved.txt"), "mine\n").unwrap();
    let (_, kept, _) = tw_flow::actions::archive::clear(&id).unwrap();
    assert!(kept.iter().any(|k| k.contains("attempt A: files that were never committed")), "{}", kept.join(" | "));
    assert_eq!(read(&Path::new(&dir_a).join("unsaved.txt")), "mine\n");
    assert!(regex::Regex::new("tw/1a-one-passes").unwrap().is_match(&git(&w.root, &["branch", "--list", "tw/1a-*"])));
    // none passes
    let id2 = w.add("None passes");
    delegate_with(&id2, json!({ "attempts.by": 2 }));
    tw_flow::store::tasks::update(kid(&id2, "A").s("id"), |c| { c.put("stage", "failed"); c.put("failure", json!({ "stage": "check", "title": "Check failed" })); Ok(tw_flow::store::tasks::Change::Write) }).unwrap();
    tw_flow::store::tasks::update(kid(&id2, "B").s("id"), |c| { c.put("stage", "nosummary"); Ok(tw_flow::store::tasks::Change::Write) }).unwrap();
    let f = settle(&id2);
    assert_eq!((f.t("stage"), f.at("failure").t("title"), f.t("msg")), ("failed".into(), "No attempt passed".into(), "No attempt passed: A omp: check (Check failed) · B omp: no summary".into()));
    assert_eq!(kids(&id2).len(), 2, "all attempts kept to look at");
    assert_eq!(row(&id2).s("state"), "error");
    assert_eq!(tw_flow::actions::finish_line::retry(&id2).unwrap().msg, "proj/2: starting over with fresh attempts");
    assert_eq!((task(&id2).t("stage"), kids(&id2).iter().map(|c| c.t("stage")).collect::<Vec<_>>()), ("attempts".into(), vec!["starting".to_string(), "starting".to_string()]));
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
