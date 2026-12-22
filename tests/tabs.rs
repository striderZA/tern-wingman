//! A task's tabs in its Tern session: the agent's tab keeps its one pane, each reviewer has a tab of its own, not focused,
//! closed again after its review, on stop, and when left over from before a restart.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use tw_flow::json::*;

fn work(n: i64) -> Value { json!({ "files": { "f.txt": format!("v{n}\n") }, "commit": format!("v{n}"), "note": format!("Did v{n}.") }) }
fn tabs_of(w: &World, t: &Obj) -> Vec<String> { w.state().arr("tabs").iter().filter(|x| x.s("workspace_id") == t.at("link").s("workspace")).map(|x| x.t("label")).collect() }
fn count(w: &World, op: &str) -> usize { calls(w).iter().filter(|c| c.as_str() == op).count() }

#[test]
fn each_review_opens_a_tab_named_after_its_round_unfocused_and_closes_it_again() {
    let w = world();
    w.script(json!({ "worker": [work(1), work(2)], "reviewer": [{ "verdict": { "meets": false, "findings": [], "text": "Not it." } }, { "verdict": { "meets": true, "findings": [], "text": "Fine." } }] }));
    let id = w.add("Fix it");
    delegate(&id);
    let mut t = settle(&id);
    for _ in 0..2 { if t.s("stage") != "approval" { t = settle(&id); } }
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    assert_eq!(tw_flow::store::reviews::review_round(&t), 2);
    // one tab per round, in the task's own space
    assert_eq!(count(&w, "tab.create"), 2);
    let labels: Vec<String> = w.state().arr("tabs").iter().map(|x| x.t("label")).collect();
    assert!(labels.iter().any(|l| l == "Reviewer #1") && labels.iter().any(|l| l == "Reviewer #2") || count(&w, "tab.close") >= 2, "{labels:?}");
    // never a pane beside the agent's, and nothing was focused
    assert_eq!(count(&w, "pane.split"), 0); assert!(w.state().arr("focus").is_empty());
    // each one closed after its review: the space is the agent's tab alone again
    assert!(count(&w, "tab.close") >= 2); assert_eq!(tabs_of(&w, &t).len(), 1); assert!(t.at("link").at("reviewer").is_null());
    assert_eq!(w.state().arr("panes").iter().filter(|p| p.s("workspace_id") == t.at("link").s("workspace")).map(|p| p.t("pane_id")).collect::<Vec<_>>(), vec![t.at("link").t("pane")]);
}

#[test]
fn a_review_under_way_the_reviewer_sits_in_its_own_tab_the_agents_tab_keeps_its_one_pane_and_stop_closes_the_tab() {
    let w = world();
    w.script(json!({ "worker": [work(1)], "reviewer": [{ "status": "working", "screen": "● Reading the diff\n" }] })); // a reviewer that is still at it
    let id = w.add("Long review");
    // what you see while the review runs, looked at once the reviewer has its brief; then you stop the task
    let seen: Rc<RefCell<Option<(Obj, Value, Vec<String>, String, String)>>> = Rc::default();
    let h = common::peer::looked(&w.peer, None, None);
    { let (fake, id, seen) = (w.peer.clone(), id.clone(), seen.clone()); *h.look.borrow_mut() = Some(Box::new(move |_, _| {
        if seen.borrow().is_some() { return; }
        let t = task(&id);
        let rv = t.at("link").at("reviewer").t("pane");
        let st = fake.st.borrow().clone();
        if rv.is_empty() || st.arr("panes").iter().find(|p| p.s("pane_id") == rv).map(|p| p.at("agent").arr("prompts").is_empty()).unwrap_or(true) { return; }
        let api = tw_flow::flow::task::h(&t);
        let tabs = st.arr("tabs").iter().filter(|x| x.s("workspace_id") == t.at("link").s("workspace")).map(|x| x.t("label")).collect();
        let names = (api.agent_get(&rv).unwrap().unwrap().t("name"), api.agent_get(t.at("link").s("pane")).unwrap().unwrap().t("name"));
        *seen.borrow_mut() = Some((t.clone(), st, tabs, names.0, names.1));
        tw_flow::actions::talk::stop(&id).unwrap();
    })); }
    delegate(&id);
    settle(&id);
    *h.look.borrow_mut() = None;
    let (t, st, tabs, rname, aname) = seen.borrow().clone().expect("the review was under way");
    let rv = t.at("link").at("reviewer");
    assert_eq!(t.s("stage"), "reviewing"); assert_eq!(tabs.len(), 2, "{tabs:?}");
    assert_ne!(rv.s("tab"), t.at("link").s("tab"));
    assert_eq!(st.arr("panes").iter().find(|p| p.s("pane_id") == rv.s("pane")).unwrap().s("tab_id"), rv.s("tab"));
    assert_eq!(st.arr("panes").iter().filter(|p| p.s("tab_id") == t.at("link").s("tab")).map(|p| p.t("pane_id")).collect::<Vec<_>>(), vec![t.at("link").t("pane")], "the agent's tab: its pane alone, as before");
    assert!(st.arr("focus").is_empty());
    // what talks to the two still finds each: the agent by the task's pane, the reviewer by its own
    assert!(rname.ends_with("-r"), "{rname}"); assert_eq!(aname, t.at("link").s("agent"));
    assert_eq!(task(&id).s("stage"), "stopped"); assert_eq!(tabs_of(&w, &t).len(), 1);
    assert!(w.pane_of(&t).at("agent").is_object(), "the agent is still there");
}

#[test]
fn a_reviewer_left_over_from_before_a_restart_is_closed_its_tab_or_from_before_reviewers_had_tabs_only_its_pane() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [work(1)] }));
    let id = w.add("Left over");
    delegate(&id);
    let t = settle(&id);
    let api = tw_flow::flow::task::h(&t);
    // the board went away mid-review: the task still names the reviewer's tab
    let made = tw_flow::tabs::open_reviewer_tab(&api, &t, 3, "", t.s("worktree"), &[], None).unwrap();
    assert_eq!(tabs_of(&w, &t).len(), 2); assert_eq!(api.pane_get(&made.pane).unwrap().s("tab_id"), made.tab);
    let rv = json!({ "tab": made.tab, "pane": made.pane, "terminal": made.terminal, "agent": "x-r", "kind": "omp" });
    tw_flow::store::tasks::update(&id, |t| { t.obj_mut("link").put("reviewer", rv); Ok(tw_flow::store::tasks::Change::Write) }).unwrap();
    tw_flow::finish::review::close_reviewer(&id);
    assert_eq!(tabs_of(&w, &t).len(), 1); assert!(task(&id).at("link").at("reviewer").is_null()); assert!(api.pane_get(&made.pane).is_none());
    // an older board's reviewer: a split in the agent's tab. That pane goes, the agent's tab and pane stay
    let split = api.pane_split(t.at("link").s("pane"), t.s("worktree"), "right", &[]).unwrap().at("pane").t("pane_id");
    let rv = json!({ "pane": split, "agent": "x-r", "kind": "omp" });
    tw_flow::store::tasks::update(&id, |t| { t.obj_mut("link").put("reviewer", rv); Ok(tw_flow::store::tasks::Change::Write) }).unwrap();
    tw_flow::finish::review::close_reviewer(&id);
    assert!(api.pane_get(&split).is_none()); assert!(api.pane_get(t.at("link").s("pane")).is_some()); assert_eq!(tabs_of(&w, &t).len(), 1);
    // a space that is gone, or a Tern that opens no tab: said, not a pane somewhere else
    let e = tw_flow::tabs::open_reviewer_tab(&api, &obj(json!({ "link": { "pane": "w9:p1", "workspace": "w9" } })), 1, "", "", &[], None).err().unwrap().msg;
    assert!(!e.is_empty(), "{e}");
    let refuse_tabs = common::peer::looked(&w.peer, None, None);
    *refuse_tabs.refuse.borrow_mut() = Some(Box::new(|op, _| (op == "tab.create").then(|| tw_flow::tern::cli::err("timeout", "timed out"))));
    let e = tw_flow::tabs::open_reviewer_tab(&api, &t, 1, "", "", &[], None).err().unwrap().msg;
    assert!(e.contains("timed out"), "{e}"); assert_eq!(tabs_of(&w, &t).len(), 1);
}
