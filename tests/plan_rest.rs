//! A plan before the build, the rest of the old suite's checks: "plan ready" as the row and the notification say it, the
//! read-only worktree, the yes and the review of the work against the plan; and the reviewer's look at a plan in tabs of its
//! own, which is no round of the task's. The board's screens and Tern's sidebar are not carried here.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::json::*;
use tw_flow::plan as P;
use tw_flow::plan::lock::is_locked;
use tw_flow::store::reviews::review_history;

const PLAN: &str = "# Plan\n\n1. Add f.txt with one line.\n2. Run the check.\n";
fn plan_world(settings: serde_json::Value) -> World {
    let w = world_with(Opts { repo: true, settings, ..Default::default() });
    w.patch(|s| s["pids"] = json!(true));
    w
}
fn last(w: &World, t: &Obj) -> String { prompts(w, t.at("link").s("pane")).last().cloned().unwrap_or_default() }

#[test]
fn plan_ready_is_said_the_worktree_stays_untouched_and_the_work_is_reviewed_against_the_plan() {
    let w = plan_world(json!({ "plan.approve": "you", "worker.agent": "omp" }));
    w.script(json!({ "worker": [{ "plan": PLAN, "files": { "early.txt": "too early\n", "a.txt": "changed\n" }, "commit": "early", "refused": true, "note": "The plan is written." },
        { "plan": "# Plan, smaller\n\n1. Add f.txt.\n", "note": "Written again." }, { "status": "working" }] }));
    let id = w.add("Work");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "plan", "{}", t.at("failure"));
    assert_eq!(t.at("plan").s("link"), P::plan_file(&t).display().to_string());
    // Unix: nothing gets in, so nothing is put back. Windows: a read-only folder still takes new files, which the board puts
    // back (listed as undone); a tracked file cannot be written and is never listed.
    let undone: Vec<String> = t.at("plan").at("undone").at("list").as_array().map(|a| a.iter().map(text).collect()).unwrap_or_default();
    if cfg!(windows) { assert!(!undone.iter().any(|f| f.starts_with("a.txt")), "a tracked file got in: {undone:?}"); }
    else { assert!(!t.at("plan").b("undone"), "nothing got in, so nothing had to be put back: {}", t.at("plan")); }
    assert!(is_locked(&t));
    assert!(!t.b("reviewRound"));
    // The row says it, and the notification.
    let r = tw_flow::shown::states::as_row(&row(&id));
    assert_eq!(tw_flow::shown::states::standing(&r), "plan ready");
    assert_eq!(tw_flow::shown::states::who_stands(&r), (String::new(), "plan ready".to_string()));
    assert_eq!(tw_flow::notify::event_of(&t), "needs you");
    assert!(tw_flow::actions::finish_line::details(&id).unwrap().at("plan").to_string().contains("Add f.txt with one line"));
    // Sent back and written again: still nothing in the repo.
    tw_flow::actions::talk::tell(&id, "Make it smaller.", false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "plan");
    let tree = std::path::Path::new(t.s("worktree")).to_path_buf();
    assert_eq!(git(&tree, &["rev-parse", "HEAD"]), t.s("baseSha"));
    // The yes: it builds in a writable worktree, on the same program.
    tw_flow::actions::plan::approve_plan(&id).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    assert_eq!(w.pane_of(&t).at("agent").s("kind"), "omp");
    assert!(!is_locked(&t));
    std::fs::write(tree.join("f.txt"), "v1\n").unwrap(); // the builder can write now
    // The review of the work is told of the plan, and where the build left it: kept with the review, and shown.
    let ch = tw_flow::store::settings::lookup::work(Some(&t));
    let brief = tw_flow::finish::review_brief::review_brief(&t, &tw_flow::finish::review_brief::Brief { text: "Done.", change: None, to_land: false, ch: &ch, earlier: None, check: "" });
    assert!(brief.contains("built from a plan that was approved before the work began"), "{brief}");
    let mut v = tw_flow::finish::review_brief::parse_verdict(&json!({ "meets": true, "text": "As planned.", "findings": [], "offPlan": ["The check was not run by hand."] }).to_string(), "", None, &[]).unwrap().unwrap();
    tw_flow::gate::stamp(&mut v, "major");
    let v = serde_json::Value::Object(v);
    tw_flow::store::tasks::update(&id, |t| { t.put("reviewRound", 1); tw_flow::store::reviews::log_review(t, &v); t.put("review", v.clone()); Ok(tw_flow::store::tasks::Change::Write) }).unwrap();
    assert_eq!(review_history(&task(&id)).last().unwrap().at("offPlan"), &json!(["The check was not run by hand."]));
}

#[test]
fn the_reviewers_look_at_a_plan_runs_in_tabs_of_its_own_and_is_no_round_of_the_tasks_reviews() {
    let w = plan_world(json!({ "plan.approve": "reviewer", "worker.agent": "omp", "review.rounds": 1, "review.when": "never" }));
    let bad = |subject: &str| json!({ "verdict": { "meets": true, "findings": [{ "severity": "major", "subject": subject, "where": "step 1", "proof": "read the plan" }], "text": "Not yet." } });
    w.script(json!({ "worker": [{ "plan": PLAN, "note": "Written." }, { "plan": PLAN, "note": "The same." }, { "plan": "# Plan with tests\n", "note": "Again." }, { "status": "working" }],
        "reviewer": [bad("Leaves out the tests."), bad("Still leaves out the tests."), { "verdict": { "meets": true, "findings": [], "text": "A good plan." } }] }));
    let id = w.add("Work");
    delegate(&id);
    let mut t = settle(&id);
    for _ in 0..2 { t = settle(&id); }
    assert_eq!(t.s("stage"), "plan", "{}", t.at("failure"));
    tw_flow::actions::talk::tell(&id, "Add the tests.", false).unwrap();
    let mut t = settle(&id);
    for _ in 0..2 { if t.s("stage") != "working" { t = settle(&id); } }
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    assert!(t.at("plan").b("built"));
    assert!(last(&w, &t).contains("Your plan is approved"), "{}", last(&w, &t));
    assert!(tw_flow::plan::go_words(&t).starts_with("Your plan is approved (the reviewer checked it against the task)"));
    // The look at a plan is no round of the task's reviews (the work itself is not reviewed here: review.when never).
    assert_eq!(review_history(&t).len(), 0);
    // Each look at the plan is a tab of its own (the call log names the operation, the label is in the request).
    assert_eq!(calls(&w).iter().filter(|c| c.as_str() == "tab.create").count(), 3, "{:?}", calls(&w));
}
