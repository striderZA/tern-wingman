//! A plan first, its setting (plan.approve): built in none, looked up nearest first, never from a
//! repo's own file, delegate, show, an automation, the Coordinator; and what the plan's writer, the builder
//! and the reviewer are told.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::json::*;
use tw_flow::plan as P;
use tw_flow::store::settings::change::{set_value, unset_value};
use tw_flow::store::settings::lookup::{lookup, setting, Scope};

fn from(name: &str, t: &Obj) -> String { lookup(name, &Scope::task(t), &tw_flow::store::settings::places::yours()).unwrap().from }


#[test]
fn what_the_plans_writer_the_builder_and_the_reviewer_are_told() {
    let w = world();
    use tw_flow::delegate::rules::{first_prompt, rules};
    let mut t = task(&w.add("Work"));
    for (k, v) in [("worktree", json!("/tmp/x")), ("branch", json!("work/1-x")), ("repoFile", json!({ "check.command": "npm test" })), ("agent", json!("codex"))] { t.put(k, v); }
    assert!(!rules(&t).contains("starts with a plan") && !first_prompt(&t).contains("plan"));
    let with = |t: &Obj, plan: serde_json::Value| { let mut x = t.clone(); x.put("plan", plan); x };
    let planning = with(&t, json!({ "asked": 1, "by": "you" }));
    let told = rules(&planning);
    assert!(told.contains("This task starts with a plan, and nothing is changed before the plan is approved"));
    assert!(told.contains("Until a message from the board says that your plan is approved: change nothing in this folder: add, edit and delete no file, commit nothing"));
    assert!(told.contains(&format!("Save it as {} (the board's own folder for this task, not the folder you work in)", P::plan_file(&t).display())));
    assert!(told.contains("Stopping with the plan written is right in this step") && told.contains("puts back whatever changed"));
    // without the preset the plan is written in the board's own words, never with the Superpowers method
    assert!(told.contains("The plan says, in plain words") && !told.contains("superpowers:writing-plans"), "{told}");
    assert!(told.contains("Commit your work on this branch"), "the rules of the work still stand, for after the yes");
    assert!(first_prompt(&planning).contains("This task starts with a plan (your rules say how): write the plan and stop. Change nothing yet."));
    assert!(!told.contains("plan mode"));
}
