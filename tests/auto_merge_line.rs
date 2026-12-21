//! Auto-merge under way: turned on while tasks wait (a green one merges at the reviewed commit, one you stepped into
//! asks), main moving under a task that may merge (a
//! conflicting catch-up goes to the agent and is reviewed), and several such tasks going one at a time: one waiting in
//! line holds no agent slot.
use crate::common;
use common::*;
use tw_flow::json::{json, Value};
use std::path::Path;
use tw_flow::finish::line::{in_line, waiting_msg};
use tw_flow::json::*;
use tw_flow::store::reviews::review_history;
use tw_flow::store::settings::change::set_value;
use tw_flow::store::settings::lookup::Scope;
use tw_flow::store::tasks::{update, Change};

fn verdict() -> Value { json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } }) }
fn work(n: i64, file: &str) -> Value { json!({ "files": { file: format!("{n}\n") }, "commit": format!("v{n}"), "note": format!("Did v{n}.") }) }
fn merged(w: &World, file: &str) -> bool { w.root.join(file).exists() }
fn pass(w: &World) { tw_flow::housekeeping::housekeeping(&w.socket, tw_flow::housekeeping::Force::Yes); }
fn big(first: &str, last: &str) -> String { let mut v = vec![first.to_string()]; v.extend((2..20).map(|i| format!("line {i}"))); v.push(last.into()); v.join("\n") + "\n" }
fn main_moves(w: &World, files: &[(&str, &str)]) -> String { for (f, t) in files { std::fs::write(w.root.join(f), t).unwrap(); } git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "main moves"]); git(&w.root, &["rev-parse", "HEAD"]) }
/// Every run of the check leaves a line outside the repo, so a test can count them.
fn counted() -> Value { json!({ "check.command": "echo run >> \"$TERN_WINGMAN_REPO/../checks.log\"" }) }
fn checks(w: &World) -> usize { read(&w.base.join("checks.log")).lines().filter(|l| !l.is_empty()).count() }
fn queued(job: &str) -> Vec<String> { tw_flow::runner::JOBS.with(|j| j.borrow().iter().filter(|(x, _, _)| x == job).map(|(_, id, _)| id.clone()).collect()) }
fn approval(w: &World, title: &str, worker: Option<Value>) -> String { let mut s = json!({ "reviewer": [verdict()] }); if let Some(x) = worker { s["worker"] = json!([x]); } w.script(s); to_approval(w, title) }

#[test]
fn auto_merge_on_a_catch_up_that_conflicts_goes_to_the_agent_and_what_the_agent_made_of_it_is_reviewed_before_it_merges() {
    let w = world_with(Opts { repo: true, settings: json!({ "workspace.cleanup": false }), repo_settings: Some(counted()), ..Default::default() });
    std::fs::write(w.root.join("big.txt"), big("line 1", "line 20")).unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["commit", "-qm", "big"]);
    let id = approval(&w, "Conflicts", Some(json!({ "files": { "big.txt": big("TASK", "line 20") }, "commit": "task", "note": "Changed the first line." })));
    let main = main_moves(&w, &[("big.txt", &big("MAIN", "line 20"))]);
    w.script(json!({ "worker": [{ "merge": main, "files": { "big.txt": big("TASK and MAIN", "line 20") }, "commit": "resolve", "note": "Resolved." }], "reviewer": [verdict()] }));
    set_value("merge.by", &json!("itself"), &Scope::you()).unwrap();
    pass(&w);
    let mut t = settle(&id);
    for _ in 0..3 { if t.s("stage") != "done" { t = settle(&id); } }
    assert_eq!(t.s("stage"), "done", "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(read(&w.root.join("big.txt")), big("TASK and MAIN", "line 20"));
    let p = prompts(&w, t.at("link").s("pane"));
    assert_eq!(p.len(), 2); assert!(regex::Regex::new(r"conflicts with main[\s\S]*Conflicting files:\n- big\.txt").unwrap().is_match(&p[1]), "{}", p[1]);
    assert!(!p[1].contains("reruns the tests instead of reviewing"), "nobody else looks before it merges");
    assert_eq!(t.i("reviewRound"), 2); assert_eq!(review_history(&t).len(), 2); assert!(!t.at("review").b("keptAt"), "the repair was reviewed");
}

#[test]
fn several_tasks_may_merge_at_once_they_go_one_at_a_time_each_catches_up_once_and_none_waits_for_you() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "workspace.cleanup": false }), repo_settings: Some(counted()), ..Default::default() });
    w.script(json!({ "worker": [work(1, "b1.txt")] })); let b = to_approval(&w, "B");
    w.script(json!({ "worker": [work(1, "c1.txt")] })); let c = to_approval(&w, "C");
    let ran = checks(&w);
    let head = |id: &str| git(Path::new(task(id).s("worktree")), &["rev-parse", "HEAD"]);
    let heads = [head(&b), head(&c)];
    // A is on its way to merge: its runner is at work and the turn is its own
    let a = w.add("A");
    update(&a, |t| { let mut m = tw_flow::store::files::marker(); m.put("job", "land"); t.put("lineTurn", m.at("started").clone()); t.put("runner", Value::Object(m)); t.put("stage", "merging"); Ok(Change::Write) }).unwrap();
    set_value("merge.by", &json!("itself"), &Scope::you()).unwrap();
    main_moves(&w, &[("other.txt", "main\n")]);
    pass(&w); settle(&b); settle(&c);
    // B and C wait behind it: nothing was merged into them and no check ran, however often the board looks
    let line = |id: &str| { let t = task(id); (t.t("stage"), in_line(&t), t.t("msg")) };
    assert_eq!([line(&b), line(&c)], [("merging".into(), true, waiting_msg(&a)), ("merging".into(), true, waiting_msg(&a))]);
    let mut order = [b.clone(), c.clone()];
    order.sort_by(|x, y| task(x).i("lineAt").cmp(&task(y).i("lineAt")).then(x.cmp(y))); // whoever joined the line first
    let [first, second] = order;
    pass(&w); settle(&b); settle(&c);
    assert_eq!([(task(&b).t("stage"), head(&b)), (task(&c).t("stage"), head(&c))], [("merging".to_string(), heads[0].clone()), ("merging".to_string(), heads[1].clone())]);
    assert_eq!(checks(&w), ran);
    // A is through: the line moves, one task at a time, the longest wait first, with nobody asked in between
    update(&a, |t| { t.put("stage", "done"); t.put("runner", Value::Null); Ok(Change::Write) }).unwrap();
    tw_flow::runner::JOBS.with(|j| j.borrow_mut().clear());
    pass(&w); assert_eq!(queued("land"), vec![first.clone()], "never two of the line at once");
    for id in [&first, &second, &first, &second] { settle(id); pass(&w); }
    assert_eq!([task(&first).t("stage"), task(&second).t("stage")], ["done", "done"], "{} {} / {} {}", task(&b).s("msg"), task(&b).at("failure"), task(&c).s("msg"), task(&c).at("failure"));
    for f in ["b1.txt", "c1.txt", "other.txt"] { assert!(merged(&w, f), "{f}"); }
    let log: Vec<String> = git(&w.root, &["log", "--format=%s", "-2"]).lines().rev().map(String::from).collect();
    let subject = |id: &str| format!("feat: {}", task(id).t("title")); // a title with no kind word is a feat
    assert_eq!(log, vec![subject(&first), subject(&second)]);
    // each took main in once, behind the merge ahead of it, and was checked once: two checks, not a chase
    assert_eq!(checks(&w), ran + 2);
    for id in [&b, &c] { assert_eq!(prompts(&w, task(id).at("link").s("pane")).len(), 1); }
}

#[test]
fn a_task_waiting_in_line_to_merge_holds_no_agent_slot_the_one_merging_does() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.agents": 2, "review.when": "never" }), ..Default::default() });
    let (a, b) = (w.add("A merges"), w.add("B waits behind A"));
    // A is at the head of the line, its runner at work; B waits behind it and runs nothing
    update(&a, |t| { let mut m = tw_flow::store::files::marker(); m.put("job", "land"); t.put("lineTurn", m.at("started").clone()); t.put("runner", Value::Object(m)); t.put("stage", "merging"); Ok(Change::Write) }).unwrap();
    update(&b, |t| { t.put("stage", "merging"); t.put("lineAt", tw_flow::clock::now()); t.put("msg", waiting_msg(&a)); Ok(Change::Write) }).unwrap();
    assert!(in_line(&task(&b)) && !in_line(&task(&a)));
    // Two slots: A holds one, so one new task starts and the next waits for a slot
    let (c, d) = (w.add("C"), w.add("D"));
    delegate(&c); delegate(&d);
    assert_eq!((task(&c).t("stage"), task(&d).t("stage")), ("starting".into(), "queued".into()));
}
