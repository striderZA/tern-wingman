//! A saved link (link.tab / link.pane) is validated against Tern before it is trusted: a confirmed closed tab is
//! forgotten and a real replacement is made, while an unreachable Tern never turns the stale link into "started".
use crate::common;
use common::*;
use serde_json::{json, Value};
use tw_flow::json::*;

fn working_world() -> (World, String, String, String) {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let id = w.add("After a close");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    let pane = t.at("link").t("pane");
    let tab = t.at("link").t("tab");
    let workspace = t.at("link").t("workspace");
    (w, id, pane, format!("{tab}|{workspace}"))
}

fn mark_failed(w: &World, id: &str) {
    tw_flow::store::tasks::update(id, |t| {
        t.put("stage", "failed"); t.put("failure", json!({ "stage": "agent", "title": "The agent stopped" }));
        Ok(tw_flow::store::tasks::Change::Write)
    }).unwrap();
    w.patch(|s| { s["jobs"] = json!([]); });
}

#[test]
fn a_confirmed_closed_tab_is_forgotten_and_a_real_replacement_is_started() {
    let (w, id, pane, old) = working_world();
    let old_sent = calls(&w).iter().filter(|c| c.starts_with(&format!("agent prompt {pane} "))).count();
    // The tab was closed with `tern close`: Tern positively no longer lists the pane, but the board's record is stale.
    w.patch(|s| { if let Some(p) = s["panes"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p.s("pane_id") == pane)) { p["unlisted"] = json!(true); } });
    mark_failed(&w, &id);
    let tabs_before = calls(&w).iter().filter(|c| c.as_str() == "workspace.create" || c.as_str() == "tab.create").count();
    delegate(&id);
    let t = settle(&id);
    assert_ne!(t.at("link").t("pane"), pane, "a real replacement pane is linked: {t:?}");
    assert_ne!(format!("{}|{}", t.at("link").t("tab"), t.at("link").t("workspace")), old, "a real replacement tab/workspace is linked");
    assert_eq!(calls(&w).iter().filter(|c| c.as_str() == "workspace.create" || c.as_str() == "tab.create").count(), tabs_before + 1, "one real tab/workspace was opened");
    assert!(w.state().arr("panes").iter().any(|p| p.s("pane_id") == t.at("link").s("pane")), "the replacement pane exists in Tern");
    assert!(!w.state().arr("panes").iter().any(|p| p.s("pane_id") == pane), "the stale board pane mapping was forgotten");
    assert_eq!(calls(&w).iter().filter(|c| c.starts_with(&format!("agent prompt {pane} "))).count(), old_sent, "the stale pane got no further prompt");
    assert!(!prompts(&w, &t.at("link").t("pane")).is_empty(), "the new pane got the prompt");
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
}

#[test]
fn an_unreachable_tern_does_not_turn_a_stale_link_into_a_started_result() {
    let (w, id, pane, _old) = working_world();
    let old_prompts = prompts(&w, &pane);
    w.patch(|s| { s["paneListedFails"] = json!(true); });
    mark_failed(&w, &id);
    let tabs_before = calls(&w).iter().filter(|c| c.as_str() == "tab.create").count();
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed", "an unreachable Tern does not report a false start: {t:?}");
    let detail = t.at("failure").s("detail").to_lowercase();
    assert!(detail.contains("did not answer") || detail.contains("unreachable"), "the failure says Tern was unreachable: {detail}");
    assert_eq!(calls(&w).iter().filter(|c| c.as_str() == "tab.create").count(), tabs_before, "no replacement tab was opened while Tern could not answer");
    assert_eq!(prompts(&w, &pane), old_prompts, "nothing was typed into the stale pane");
}

#[test]
fn a_saved_link_that_is_still_listed_is_continued_without_a_second_tab() {
    let (w, id, pane, old) = working_world();
    let old_prompts = prompts(&w, &pane);
    mark_failed(&w, &id);
    let tabs_before = calls(&w).iter().filter(|c| c.as_str() == "tab.create").count();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.at("link").t("pane"), pane, "the live pane is reused");
    assert_eq!(format!("{}|{}", t.at("link").t("tab"), t.at("link").t("workspace")), old);
    assert_eq!(calls(&w).iter().filter(|c| c.as_str() == "tab.create").count(), tabs_before, "no second tab for a live agent");
    assert_eq!(prompts(&w, &pane).len(), old_prompts.len() + 1, "the live agent got the prompt once");
}
