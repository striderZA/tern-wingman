//! A plan before the build (plan.approve): the plan written in a read-only worktree, "plan ready" until your yes, sent back
//! with your words, and the build from it afterwards.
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
fn plan_approve_you_waits_as_plan_ready_and_the_yes_starts_the_build() {
    let w = plan_world(json!({ "plan.approve": "you", "worker.agent": "omp" }));
    w.script(json!({ "worker": [{ "plan": PLAN, "files": { "early.txt": "too early\n", "a.txt": "changed\n" }, "commit": "early", "refused": true, "note": "The plan is written." },
        { "plan": "# Plan, smaller\n\n1. Add f.txt.\n", "note": "Written again." }, { "status": "working" }] }));
    let id = w.add("Work");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "plan", "{}", t.at("failure"));
    assert_eq!(t.at("plan").s("link"), P::plan_file(&t).display().to_string());
    assert_eq!((t.at("plan").s("by"), t.at("plan").s("words")), ("you", "Plan"));
    assert!(!t.at("plan").b("approvedAt"));
    assert_eq!(tw_flow::plan::read_plan(&t), PLAN.trim());
    let tree = std::path::Path::new(t.s("worktree"));
    assert_eq!(git(tree, &["rev-parse", "HEAD"]), t.s("baseSha"));
    assert_eq!(git(tree, &["status", "--porcelain"]), "");
    assert!(!tree.join("early.txt").exists());
    assert_eq!(read(&tree.join("a.txt")), "one\n");
    assert!(is_locked(&t));
    // Unix: nothing gets in, so nothing is put back. Windows: a read-only folder still takes new files, which the board puts
    // back (listed as undone); a tracked file cannot be written and is never listed.
    let undone: Vec<String> = t.at("plan").at("undone").at("list").as_array().map(|a| a.iter().map(text).collect()).unwrap_or_default();
    if cfg!(windows) { assert!(!undone.iter().any(|f| f.starts_with("a.txt")), "a tracked file got in: {undone:?}"); }
    else { assert!(!t.at("plan").b("undone"), "nothing got in, so nothing had to be put back: {}", t.at("plan")); }
    assert!(!t.b("reviewRound"));
    let a = agent_of(&w, t.at("link").s("pane"));
    assert_eq!(a.s("kind"), "omp");
    assert!(!t.b("review") && !t.b("pr"));
    let r = row(&id);
    assert_eq!((r.s("state"), r.s("kind")), ("blocked", "permission"));
    assert_eq!(tw_flow::shown::states::group_of(&tw_flow::shown::states::as_row(&r)), "needs you");
    let sr = tw_flow::shown::states::as_row(&r);
    assert_eq!(tw_flow::shown::states::standing(&sr), "plan ready");
    assert_eq!(tw_flow::shown::states::who_stands(&sr), (String::new(), "plan ready".to_string()));
    assert_eq!(tw_flow::notify::event_of(&t), "needs you");
    assert!(tw_flow::actions::finish_line::details(&id).unwrap().at("plan").to_string().contains("Add f.txt with one line"));
    // A reply sends the plan back with those words, and it is written again.
    assert_eq!(tw_flow::actions::talk::tell(&id, "Make it smaller.", false).unwrap().msg, "The plan went back to its writer with your words");
    assert!(prompts(&w, t.at("link").s("pane")).last().unwrap().starts_with("Your plan is not approved. The human read it and sent it back with these words:\n\nMake it smaller."));
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("plan").s("words"), t.at("plan").i("backs")), ("plan", "Plan, smaller", 1));
    assert_eq!(git(tree, &["rev-parse", "HEAD"]), t.s("baseSha"));
    // The yes: the program is started again outside the mount, and builds.
    tw_flow::actions::plan::approve_plan(&id).unwrap();
    assert_eq!(task(&id).s("stage"), "starting");
    assert_eq!(task(&id).at("plan").s("approvedBy"), "you");
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    assert!(t.at("plan").b("built"));
    assert!(!is_locked(&t));
    assert_eq!(w.pane_of(&t).at("agent").s("kind"), "omp");
    assert!(regex::Regex::new(r"(?s)Your plan is approved.*Build it now, exactly that plan").unwrap().is_match(prompts(&w, t.at("link").s("pane")).last().unwrap()));
    assert!(tw_flow::actions::plan::approve_plan(&id).unwrap_err().msg.contains("no plan that waits for a yes"));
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
fn plan_approve_reviewer_sends_a_failing_plan_back_and_builds_one_that_passes() {
    let w = plan_world(json!({ "plan.approve": "reviewer", "worker.agent": "omp", "review.rounds": 1, "review.when": "never" }));
    let bad = |subject: &str| json!({ "verdict": { "meets": true, "findings": [{ "severity": "major", "subject": subject, "where": "step 1", "proof": "read the plan" }], "text": "Not yet." } });
    w.script(json!({ "worker": [{ "plan": PLAN, "note": "Written." }, { "plan": PLAN, "note": "The same." }, { "plan": "# Plan with tests\n", "note": "Again." }, { "status": "working" }],
        "reviewer": [bad("Leaves out the tests."), bad("Still leaves out the tests."), { "verdict": { "meets": true, "findings": [], "text": "A good plan." } }] }));
    let id = w.add("Work");
    delegate(&id);
    let mut t = settle(&id);
    for _ in 0..2 { t = settle(&id); }
    assert_eq!(t.s("stage"), "plan", "{}", t.at("failure"));
    assert!(t.s("msg").contains("The reviewer did not pass the plan (1 major): yours to judge"), "{}", t.s("msg"));
    assert_eq!(t.at("plan").i("rounds"), 1);
    let p = prompts(&w, t.at("link").s("pane"));
    assert!(p[1].starts_with("Your plan is not approved. The reviewer checked it against the task and found:\n\nFail · 1 major") && p[1].contains("Leaves out the tests."), "{}", p[1]);
    tw_flow::actions::talk::tell(&id, "Add the tests.", false).unwrap();
    let mut t = settle(&id);
    for _ in 0..2 { if t.s("stage") != "working" { t = settle(&id); } }
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    assert_eq!((t.at("plan").s("approvedBy"), t.at("plan").s("words")), ("reviewer", "Plan with tests"));
    assert_eq!(t.at("plan").at("review").at("pass"), &json!(true));
    assert!(t.at("plan").b("built"));
    assert!(last(&w, &t).contains("Your plan is approved"), "{}", last(&w, &t));
    assert!(tw_flow::plan::go_words(&t).starts_with("Your plan is approved (the reviewer checked it against the task)"));
    // The look at a plan is no round of the task's reviews (the work itself is not reviewed here: review.when never).
    assert_eq!(review_history(&t).len(), 0);
    // Each look at the plan is a tab of its own (the call log names the operation, the label is in the request).
    assert_eq!(calls(&w).iter().filter(|c| c.as_str() == "tab.create").count(), 3, "{:?}", calls(&w));
    assert!(!t.b("reviewRound") && !t.b("review"));
}

#[test]
fn a_plan_that_fans_out_into_attempts_hands_attempt_a_the_branch_with_its_ownership() {
    let w = plan_world(json!({ "plan.approve": "you", "worker.agent": "omp" }));
    w.script(json!({ "worker": [{ "plan": PLAN, "note": "The plan is written." }, { "status": "working" }, { "status": "working" }] }));
    let id = w.add("Work");
    delegate_with(&id, json!({ "attempts.by": 2 }));
    let t = settle(&id);
    assert_eq!(t.s("stage"), "plan", "{}", t.at("failure"));
    assert!(t.b("ownBranch"), "the branch the plan was written on is the board's");
    tw_flow::actions::plan::approve_plan(&id).unwrap();
    let t = settle_all(&id);
    assert!(!t.b("ownBranch") && !t.b("branch"), "the task holds no branch of its own while its attempts work");
    let a = kid(&id, "A");
    assert!(a.b("ownBranch") && git(&w.root, &["branch", "--list", a.s("branch")]).contains(a.s("branch")), "{a:?}");
    // Thrown away, it takes its board-made branch with it.
    assert_eq!(tw_flow::attempts::adopt::discard(&t, &a), "");
    assert_eq!(git(&w.root, &["branch", "--list", a.s("branch")]), "");
}
