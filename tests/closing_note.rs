//! Where an agent writes for the board: the task's own folder in the board's data folder, never the folder it works in;
//! a cleaned-up task leaves no note behind. (The old place of agents started by an older version is not carried: this
//! port has no older version to upgrade from.)
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use tw_flow::flow::task::{note_file, review_dir};
use tw_flow::json::*;
use tw_flow::store::files::dir_of;

fn write(file: &Path, text: &str, ahead: u64) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
    let at = std::time::SystemTime::now() + std::time::Duration::from_millis(ahead);
    std::fs::File::options().write(true).open(file).unwrap().set_modified(at).unwrap();
}
fn end_turn(w: &World, t: &Obj) {
    let pane = t.at("link").t("pane");
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!("done"); p["agent"]["seq"] = json!(seq); p["agent"]["completion"] = json!(seq); } } });
}
/// A task whose agent is in its first turn, in a plain folder: no worktree, so it works in the folder itself.
fn working(w: &World, title: &str) -> Obj {
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add(title);
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    t
}

#[test]
fn the_closing_note_and_the_review_s_files_are_in_the_task_s_own_folder_the_folder_worked_in_gets_nothing_and_loses_nothing() {
    let w = world_with(Opts { repo: false, ..Default::default() });
    let t = working(&w, "Plain folder");
    let dir = dir_of(t.s("id"));
    assert_eq!(t.at("ownNote"), &json!(true));
    assert_eq!((note_file(&t), review_dir(&t)), (dir.join("closing-note.md"), dir.join("review")));
    assert!(note_file(&t).starts_with(tw_flow::store::files::data_dir()));
    assert!(!w.root.join(".tern-wingman").exists());
    // both are told the full path, and neither is told to write into the folder it is in
    let ch = tw_flow::store::settings::lookup::work(Some(&t));
    let brief = tw_flow::finish::review_brief::review_brief(&t, &tw_flow::finish::review_brief::Brief { text: "Did it.", change: Some(&json!({ "head": "abc1234" })), to_land: true, ch: &ch, earlier: None, check: "" });
    let mut said = vec![tw_flow::delegate::rules::rules(&t), tw_flow::flow::send::note_rule(&t), brief];
    for p in w.state().arr("panes") { said.extend(p.at("agent").arr("prompts").iter().map(text)); }
    let said = said.join("\n");
    assert!(said.contains(&note_file(&t).display().to_string()));
    assert!(said.contains(&format!("{}/verdict.json", review_dir(&t).display())));
    assert!(!regex::Regex::new(r#"(?m)(^|[\s"'`(])\.tern-wingman/"#).unwrap().is_match(&said), "{said}");
    // cleaned up: its own note is gone with the task
    write(&note_file(&t), "Done here.", 50);
    end_turn(&w, &t);
    let done = settle(t.s("id"));
    assert_eq!((done.s("stage"), done.s("msg")), ("done", "Done here."), "{}", done.at("failure"));
    assert!(done.b("cleaned"));
    assert!(!note_file(&done).exists());
    tw_flow::actions::archive::clear(t.s("id")).unwrap();
    assert!(tw_flow::store::tasks::get(t.s("id")).is_none());
}

