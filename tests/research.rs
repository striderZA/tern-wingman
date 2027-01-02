//! Research only (research.only, --research): the agent changes nothing in the repo, writes a report in the task's
//! folder among the board's reports, is reviewed on that report, and the task ends as done with nothing to merge;
//! one that changed the repo is sent back and, after its rounds, waits for you saying why.
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use tw_flow::actions::filing;
use tw_flow::json::*;
use tw_flow::research::start_mark;

fn add_research(w: &World, title: &str) -> String { filing::add(&w.root, title, filing::AddOpts { research: Some(true), ..Default::default() }).unwrap().t("id") }
fn all_prompts(w: &World, t: &Obj) -> String { prompts(w, t.at("link").s("pane")).join("\n---\n") }
fn has(text: &str, re: &str) -> bool { regex::Regex::new(re).unwrap().is_match(text) }
fn changes(t: &Obj, dir: &Path) -> Vec<String> { tw_flow::research::changes_of(t, dir).unwrap_or_else(|| panic!("no mark")) }

#[test]
fn a_research_task_that_changed_the_repo_is_sent_back_and_after_its_rounds_waits_for_you() {
    let w = world_with(Opts { repo: true, origin: true, settings: json!({ "review.rounds": 1, "review.when": "never" }), repo_settings: Some(json!({ "check.command": "exit 1" })) });
    w.script(json!({ "worker": [{ "files": { "docs/report.md": "found\n" }, "commit": "the report", "note": "Wrote the report." }, { "files": { "notes.txt": "more\n" }, "note": "Looked again." }] }));
    let id = add_research(&w, "Research the options");
    delegate(&id);
    let mut t = settle(&id);
    for _ in 0..2 { if t.s("stage") != "failed" { t = settle(&id); } }
    assert_eq!(t.s("stage"), "failed", "{}", t.s("msg"));
    assert_eq!(t.s("msg"), "Research only, but its agent changed the repo again after 1 round (3 changes in the repo): nothing was pushed, opened or merged");
    assert_eq!((t.at("failure").s("stage"), t.at("failure").at("agentCanFix")), ("research", &json!(true)));
    let d = t.at("failure").s("detail");
    assert!(d.contains("- docs/report.md") && d.contains("- notes.txt") && d.contains("- (1 commit added)"), "{d}");
    assert!(t.at("failure").s("next").contains("tern-wingman set research.only false --task proj/1) and delegates it again"));
    let said = all_prompts(&w, &t);
    assert_eq!(said.matches("This task is research only, and you changed the repo").count(), 1);
    assert!(has(&said, r"you changed the repo \(2 changes in the repo\)[\s\S]*- docs/report\.md\n- \(1 commit added\)"), "{said}");
    assert!(said.contains(&format!("save the report in {}/ (outside the repo)", tw_flow::store::files::reports_dir().join("proj").join("1").display())), "{said}");
    assert!(!t.b("pr"));
    assert_eq!(gh_log(&w), "", "nothing left the machine");
    assert_eq!(git(&w.root, &["ls-remote", "origin"]).lines().filter(|l| l.contains(t.s("branch"))).count(), 0, "nothing pushed");
    // It cannot be merged, by you or by itself.
    let mut unreviewed = t.clone();
    unreviewed.put("stage", "approval"); unreviewed.put("reviewedHead", "abc"); unreviewed.put("failure", serde_json::Value::Null);
    let mut s = unreviewed.at("settings").as_object().cloned().unwrap_or_default(); s.insert("review.when".into(), json!("never")); unreviewed.put("settings", serde_json::Value::Object(s));
    assert!(!tw_flow::finish::auto_merge::green(&unreviewed));
    let mut ordinary = unreviewed.clone(); ordinary.put("research", false);
    assert!(tw_flow::finish::auto_merge::green(&ordinary));
    let tree = Path::new(t.s("worktree"));
    assert!(tree.join("notes.txt").exists(), "left as the agent left it");
    // Every change undone, the step is tried again: done, with nothing to merge, and the line says no report was found.
    git(tree, &["reset", "-q", "--hard", t.s("baseSha")]);
    std::fs::remove_file(tree.join("notes.txt")).ok();
    assert_eq!(tw_flow::research::changes_of(&t, tree), Some(vec![]));
    // A commit that changes no file is a change as well.
    git(tree, &["commit", "-q", "--allow-empty", "-m", "nothing"]);
    assert_eq!(changes(&t, tree), vec!["(1 commit added)"]);
    // So is a merge that changes no file: every commit on the branch counts.
    git(tree, &["reset", "-q", "--hard", t.s("baseSha")]);
    let merge = git(tree, &["commit-tree", "HEAD^{tree}", "-p", "HEAD", "-p", "HEAD", "-m", "empty merge"]);
    git(tree, &["reset", "-q", "--hard", &merge]);
    assert_eq!(changes(&t, tree), vec!["(1 commit added)"]);
    git(tree, &["reset", "-q", "--hard", t.s("baseSha")]);
    assert_eq!(changes(&t, tree), Vec::<String>::new());
    tw_flow::actions::finish_line::retry(&id).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert!(t.s("msg").contains("Looked again. No report was found."), "{}", t.s("msg"));
    assert!(!t.b("report"), "no report was written");
}

#[test]
fn a_research_task_that_changed_nothing_is_done_with_its_report_kept_and_reviewed() {
    let w = world_with(Opts { repo: true, repo_settings: Some(json!({ "check.command": "exit 1" })), ..Default::default() });
    let page = "<!doctype html><title>Report</title><h1>What I found</h1>";
    let dir = tw_flow::store::files::reports_dir().join("proj").join("1");
    std::fs::create_dir_all(&dir).unwrap(); std::fs::write(dir.join("index.html"), page).unwrap();
    w.script(json!({ "worker": [{ "note": "The build is slow because of X." }], "reviewer": [{ "verdict": { "meets": true, "text": "The report answers it.", "findings": [] }, "evidence": { "out.txt": "ran it\n" } }] }));
    let id = add_research(&w, "Why is the build slow");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert!(t.s("msg").contains("The build is slow because of X.") && !t.s("msg").contains("No report"), "{}", t.s("msg"));
    assert_eq!(t.at("report").s("file"), "index.html");
    assert_eq!(t.at("report").s("link"), dir.join("index.html").display().to_string());
    assert!(tw_flow::store::files::artifacts_dir(&id).join("out.txt").exists(), "the evidence, beside it");
    let d = tw_flow::actions::finish_line::details(&id).unwrap();
    assert_eq!((d.at("report"), d.at("research")), (t.at("report"), &json!(true)));
    assert_eq!(tw_flow::store::reviews::review_history(&t).len(), 1);
    assert!(t.at("review").is_object() && !t.b("pr"));
    assert_eq!(gh_log(&w), "", "nothing checked, pushed, opened or merged");
    // In your own checkout a change is found too: what was changed there already is yours and is not counted, what
    // the agent changed is, and it is told never to reset your checkout.
    std::fs::write(w.root.join("mine.txt"), "yours\n").unwrap();
    std::fs::write(w.root.join("my notes.txt"), "yours too\n").unwrap(); // a name git would quote
    w.script(json!({ "worker": [{ "files": { "a.txt": "edited\n" }, "note": "Looked." }, { "note": "Still looked." }] }));
    let own = add_research(&w, "Look at a.txt");
    tw_flow::store::tasks::patch(&own, |t| { t.put("startedOnce", true); }).unwrap();
    delegate_with(&own, json!({ "review.when": "never", "review.rounds": 1 }));
    let mut o = settle(&own);
    for _ in 0..2 { if o.s("stage") != "failed" { o = settle(&own); } }
    assert_eq!(o.s("stage"), "failed", "{}", o.s("msg"));
    assert!(!o.b("worktree"));
    assert!(o.s("msg").contains("changed the repo again after 1 round (1 change in the repo)"), "{}", o.s("msg"));
    let f = o.at("failure");
    assert!(f.s("detail").contains("- a.txt") && !f.s("detail").contains("mine.txt"), "{f}");
    assert!(f.s("next").contains("never reset or clean the checkout"), "{f}");
    assert!(all_prompts(&w, &o).contains("undo only what you changed yourself"));
    // Put back as it was, it is no change any more.
    std::fs::write(w.root.join("a.txt"), "one\n").unwrap();
    assert_eq!(changes(&task(&own), &w.root), Vec::<String>::new());
    // What is staged counts by itself: the agent's content staged, the file put back as you had it.
    std::fs::write(w.root.join("mine.txt"), "the agent's\n").unwrap(); git(&w.root, &["add", "mine.txt"]); std::fs::write(w.root.join("mine.txt"), "yours\n").unwrap();
    assert_eq!(changes(&task(&own), &w.root), vec!["mine.txt"]);
    // So does the executable flag, set in what is staged alone: the same content, the working file untouched.
    git(&w.root, &["reset", "-q", "--", "mine.txt"]); git(&w.root, &["add", "mine.txt"]);
    let staged = obj(json!({ "startMark": start_mark(&w.root) }));
    git(&w.root, &["update-index", "--chmod=+x", "mine.txt"]);
    assert_eq!(changes(&staged, &w.root), vec!["mine.txt"]);
    // And a file git was told not to look at: edited, it is in no status, and is found all the same.
    git(&w.root, &["update-index", "--assume-unchanged", "a.txt"]); std::fs::write(w.root.join("a.txt"), "hidden edit\n").unwrap();
    assert!(changes(&staged, &w.root).contains(&"a.txt".to_string()));
    std::fs::write(w.root.join("a.txt"), "one\n").unwrap(); git(&w.root, &["update-index", "--no-assume-unchanged", "a.txt"]);
    git(&w.root, &["reset", "-q", "--", "mine.txt"]);
    // A file of yours that was changed already, edited again, under a name with a blank in it.
    std::fs::write(w.root.join("my notes.txt"), "the agent's\n").unwrap();
    assert_eq!(changes(&task(&own), &w.root), vec!["my notes.txt"]);
}

#[test]
fn every_agent_is_told_a_report_never_goes_into_the_repo_and_a_research_task_changes_nothing() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = add_research(&w, "Look into it");
    delegate(&id);
    settle(&id);
    let rules = read(&tw_flow::store::files::dir_of(&id).join("rules.md"));
    assert!(rules.contains("research only"), "{rules}");
    assert!(rules.contains("never") && rules.contains("report"), "{rules}");
    assert!(tw_flow::research::is_research(&task(&id)));
}
