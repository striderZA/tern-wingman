//! Reports and research only, more: any task's report and its link, the row and the panel saying research only, the
//! repo's own file and an automation holding the setting, what the old switch saved read as the setting, and the
//! settings page's row for it.
use crate::common;
use common::*;
use serde_json::{json, Value};
use tw_flow::actions::filing;
use tw_flow::automations::list as L;
use tw_flow::json::*;
use tw_flow::research::{is_research, keep_report, report_folder};
use tw_flow::store::settings::{change::{set_value, unset_value}, lookup::{lookup, Scope}, places::yours};

const NAME: &str = "research.only";
fn re(r: &str, s: &str) -> bool { regex::Regex::new(r).unwrap().is_match(s) }
fn write_report(id: &str, name: &str, body: &str) { let dir = report_folder(&obj(json!({ "id": id }))); std::fs::create_dir_all(&dir).unwrap(); std::fs::write(dir.join(name), body).unwrap(); }
fn add_with(w: &World, title: &str, research: Option<bool>) -> String { filing::add(&w.root, title, filing::AddOpts { research, ..Default::default() }).unwrap().t("id") }
fn at(id: &str) -> (Value, String) { let r = lookup(NAME, &Scope::task(&task(id)), &yours()).unwrap(); (r.value, r.from) }
fn put(id: &str, k: &str, v: Value) { tw_flow::store::tasks::patch(id, |t| { t.put(k, v); }).unwrap(); }

#[test]
fn any_task_may_write_a_report_and_the_first_page_of_its_folder_gets_the_link() {
    let w = world_with(Opts { repo: false, ..Default::default() });
    let t = task(&w.add("Fix it and say why"));
    assert_eq!(keep_report(&t), None, "none written");
    write_report(t.s("id"), "notes.md", "n"); write_report(t.s("id"), "report.md", "# Why");
    let kept = keep_report(&t).unwrap();
    let want = tw_flow::research::report_folder(&t).join("report.md").display().to_string();
    assert_eq!((kept.s("file"), kept.s("link")), ("report.md", want.as_str()));
    write_report(t.s("id"), "index.html", "<!doctype html><title>Report</title><h1>What I found</h1>");
    assert_eq!(keep_report(&t).unwrap().s("file"), "index.html");
}


#[test]
fn the_repos_own_file_may_say_it_and_an_automation_holds_it_as_one_of_its_settings() {
    let w = world_with(Opts { repo: true, repo_settings: Some(json!({ "research": { "only": true } })), ..Default::default() });
    let id = w.add("Look around");
    assert_eq!(at(&id), (json!(true), "the repo's file".into()));
    assert!(is_research(&task(&id)));
    assert!(re(r"\n {2}research\.only +true +the repo's file\n", &tw_flow::store::settings::show::show_text(&Scope::task(&task(&id)))));
    let off = add_with(&w, "Change it", Some(false));
    assert_eq!(at(&off), (json!(false), "this task".into()));
    assert!(!is_research(&task(&off)));
    // An automation: its next task as the repo says, until the automation says otherwise.
    let a = L::add(L::Add { name: "Nightly", prompt: "Look.", trigger: Some(json!({ "kind": "event", "event": "merged" })), repo: "", folder: &w.root, settings: Obj::new(), research: None }).unwrap();
    assert_eq!(a.at("settings"), &json!({}));
    assert!(L::research_only(&a));
    assert_eq!(L::setting_rows(&a).into_iter().find(|r| r.name == NAME).unwrap().from, "the repo's file");
    assert_eq!(L::set_setting(a.s("id"), NAME, &json!("false")).unwrap().unwrap().from, "this automation");
    assert!(!L::research_only(&L::find(a.s("id")).unwrap()));
    assert_eq!(tw_flow::automations::show::describe(&L::find(a.s("id")).unwrap(), tw_flow::clock::now()).at("research"), &json!(false));
    L::change(a.s("id"), None, None, None, None, Some(true)).unwrap();
    assert_eq!(L::find(a.s("id")).unwrap().at("settings"), &json!({ NAME: true }));
    L::unset_setting(a.s("id"), NAME).unwrap();
    assert_eq!(L::find(a.s("id")).unwrap().at("settings"), &json!({}));
    assert!(L::research_only(&L::find(a.s("id")).unwrap()));
}


