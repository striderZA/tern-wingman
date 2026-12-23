//! Snapshots of the native view (the JSON Tern is sent, for the states the board has) and checks of what an event of
//! Tern's nodes does to the state. A snapshot is a file under `tests/snapshots/`; `UPDATE_SNAPSHOTS=1 cargo test` writes
//! them, and a change that moves one is read in the diff before it is kept.
use super::input::from_event;
use super::view;
use crate::board::data::Data;
use crate::board::keys::Press;
use crate::board::state::{Ctx, Rec, State};
use crate::board::update::{list::relist, update, Effect, Event};
use crate::json::*;

const NOW: i64 = 1_000_000_000;
pub fn home() {
    static HOME: std::sync::Once = std::sync::Once::new();
    HOME.call_once(|| {
        let home = std::env::temp_dir().join(format!("tw-view-test-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        // SAFETY: runs once, before any test in this process reads settings.
        unsafe {
            std::env::set_var("TERN_WINGMAN_HOME", &home);
            std::env::set_var("TERN_WINGMAN_DATA_DIR", home.join("data"));
            std::env::set_var("TERN_WINGMAN_CONFIG_DIR", home.join("config"));
        }
    });
    crate::clock::set(Some(NOW));
}
fn task(id: &str, title: &str, extra: Value) -> Rec {
    let mut o = obj(json!({ "id": format!("repo/{id}"), "title": title, "state": "idle", "stage": "todo", "at": NOW - 3_600_000, "created": NOW - 7_200_000 }));
    for (k, v) in extra.as_object().cloned().unwrap_or_default() { o.insert(k, v); }
    Rec::new(o)
}
/// A board with one task in each state, the one that waits for your yes selected.
pub fn board() -> State {
    home();
    let items = vec![
        task("1", "Ask which colour", json!({ "state": "blocked", "kind": "question", "stage": "asks", "agent": true, "note": "Which colour should the header be?", "msg": "Which colour should the header be?", "at": NOW - 240_000, "app": "omp" })),
        task("2", "Fix the login", json!({ "state": "blocked", "kind": "permission", "stage": "approval", "agent": true, "pr": "https://github.com/o/r/pull/18", "prState": "passing", "said": "Done: the login keeps its session.", "stat": "3 files changed, 40 insertions(+), 2 deletions(-)", "at": NOW - 120_000, "app": "omp" })),
        task("3", "Tidy the docs", json!({ "state": "working", "stage": "working", "agent": true, "progress": 40, "eta": 12, "note": "Running the tests", "msg": "Running the tests", "at": NOW - 600_000, "app": "omp" })),
        task("4", "Rename the hint line", json!({ "description": "Rename the hint line to `keys`." })),
        task("5", "Blue while the reviewer works", json!({ "state": "done", "stage": "done", "at": NOW - 86_400_000 })),
    ];
    let mut s = State::new(Ctx::default(), Data { items, loaded: true, repo: "repo".into(), host: "this-pc".into(), ..Default::default() });
    s.side = true;
    s.now = NOW;
    relist(&mut s);
    s.sel = "repo/2".into();
    relist(&mut s);
    s
}
fn key(s: &mut State, c: &str) -> Vec<Effect> { update(s, Event::Key(Press::chord(c))) }
fn typed(s: &mut State, text: &str) { for c in text.chars() { update(s, Event::Key(Press::char(c))); } }
fn events(s: &mut State, ev: Value) -> Vec<Effect> { from_event(s, &ev).into_iter().flat_map(|e| update(s, e)).collect() }

/// The snapshot `name`: compared with its file; written when `UPDATE_SNAPSHOTS` is set or the file is not there yet in a
/// local run (never in CI).
fn snap(name: &str, v: &Value) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("snapshots").join(format!("{name}.json"));
    let now = serde_json::to_string_pretty(v).unwrap() + "\n";
    if std::env::var("UPDATE_SNAPSHOTS").is_ok() { std::fs::create_dir_all(path.parent().unwrap()).unwrap(); std::fs::write(&path, &now).unwrap(); return; }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no snapshot {name}: run UPDATE_SNAPSHOTS=1 cargo test"));
    assert!(want.replace("\r\n", "\n") == now, "the view `{name}` changed: UPDATE_SNAPSHOTS=1 cargo test writes it, and the diff of {} is read before it is kept", path.display());
}
/// Every node of a view, to look things up in it.
fn find<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    if v.get("k").and_then(|k| k.as_str()).is_some() && v.pointer("/p/key").and_then(|k| k.as_str()) == Some(key) { out.push(v); }
    for c in v.get("c").and_then(|c| c.as_array()).into_iter().flatten() { find(c, key, out); }
}
fn node<'a>(v: &'a Value, key: &str) -> &'a Value { let mut o = vec![]; find(v, key, &mut o); o.into_iter().next().unwrap_or_else(|| panic!("no node keyed {key}")) }
fn has(v: &Value, key: &str) -> bool { let mut o = vec![]; find(v, key, &mut o); !o.is_empty() }

#[test]
fn the_list_page_is_a_table_of_every_row_with_tabs_and_the_selected_card() {
    let s = board();
    let v = view(&s);
    snap("list", &v);
    let table = node(&v["main"], "table");
    let ids: Vec<&str> = table["p"]["rows"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert!(ids.contains(&"repo/1") && ids.contains(&"repo/2") && ids.contains(&"repo/3") && ids.contains(&"repo/4"), "{ids:?}");
    assert!(ids.iter().any(|i| i.starts_with("head:")), "headings are rows: {ids:?}");
    assert_eq!(table["p"]["selected"], "repo/2");
    let tabs = node(&v["main"], "tabs");
    assert_eq!(tabs["p"]["active"], "show:0");
    assert_eq!(tabs["p"]["items"].as_array().unwrap().len(), 8);
    assert_eq!(tabs["p"]["items"][1]["label"], "Needs you 1");
    let detail = node(&v["main"], "detail");
    assert_eq!(detail["p"]["head"], "#2  Fix the login".replace("#2", "#2"));
    assert!(has(detail, "bar"), "the card has its buttons");
}
#[test]
fn tones_are_terns_and_each_meaning_has_one() {
    let s = board();
    let v = view(&s);
    let table = node(&v["main"], "table");
    let tone_of = |id: &str| -> String { let r = table["p"]["rows"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap(); r["cells"]["stage"]["badge"]["tone"].as_str().unwrap().to_string() };
    assert_eq!(tone_of("repo/1"), "error");
    assert_eq!(tone_of("repo/2"), "success");
    assert_eq!(tone_of("repo/3"), "warning");
}
#[test]
fn a_tab_picked_shows_that_filter_and_the_table_follows() {
    let mut s = board();
    events(&mut s, json!({ "ev": "select", "id": "main.tabs", "item": "show:1" }));
    assert_eq!(s.show, 1);
    let v = view(&s);
    let table = node(&v["main"], "table");
    let ids: Vec<&str> = table["p"]["rows"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).filter(|i| !i.starts_with("head:")).collect();
    assert_eq!(ids, vec!["repo/1"]);
    assert_eq!(node(&v["main"], "tabs")["p"]["active"], "show:1");
}
#[test]
fn a_row_picked_is_the_selection_a_heading_picked_folds_and_a_double_click_opens_the_whole_task() {
    let mut s = board();
    events(&mut s, json!({ "ev": "select", "id": "main.table", "item": "repo/3" }));
    assert_eq!(s.sel, "repo/3");
    let head = s.rows.iter().find_map(|r| if let crate::board::state::Row::Head { id, .. } = r { Some(id.clone()) } else { None }).unwrap();
    events(&mut s, json!({ "ev": "select", "id": "main.table", "item": head }));
    assert!(s.folded.contains(&head), "a click on a heading folds it");
    events(&mut s, json!({ "ev": "select", "id": "main.table", "item": head }));
    assert!(!s.folded.contains(&head), "and again unfolds it");
    events(&mut s, json!({ "ev": "activate", "id": "main.table", "item": "repo/3" }));
    assert!(s.full, "a double click opens the whole task");
    let v = view(&s);
    snap("whole_task", &v);
    assert!(has(&v["main"], "detail"));
    assert!(!has(&v["main"], "tabs"), "the whole page has no tabs");
}
#[test]
fn a_click_selects_nothing_while_words_are_typed() {
    let mut s = board();
    typed(&mut s, "hello");
    events(&mut s, json!({ "ev": "select", "id": "main.table", "item": "repo/3" }));
    assert_eq!(s.sel, "repo/2", "who gets the words is locked");
    assert!(s.msg.starts_with("Send or put away"));
}
#[test]
fn a_button_and_a_row_menu_entry_do_what_their_key_does() {
    let mut s = board();
    // The card's primary action on a task ready for your yes is Approve: it asks first, as ctrl+l does.
    let acts = super::acts::acts(&s, s.current().unwrap());
    assert_eq!(acts[0].label, "Approve");
    events(&mut s, json!({ "ev": "action", "id": "main.detail.k:yes", "act": "k:yes" }));
    let ask = s.ask.clone().expect("approve asks first");
    assert!(ask.q.contains("Fix the login"), "{}", ask.q);
    let v = view(&s);
    snap("ask", &v);
    assert!(has(&v["layer"], "ask"));
    events(&mut s, json!({ "ev": "action", "id": "layer.ask.k:sayNo", "act": "k:sayNo" }));
    assert!(s.ask.is_none());
    // A row's menu: its entry names an action of that row.
    let menu = view(&s);
    let rows = node(&menu["main"], "table")["p"]["rows"].as_array().unwrap().clone();
    let m: Vec<&str> = rows.iter().find(|r| r["id"] == "repo/4").unwrap()["menu"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
    assert!(m.contains(&"Put an agent on it") && m.contains(&"Remove"), "{m:?}");
    events(&mut s, json!({ "ev": "action", "id": "main.table", "act": "Remove", "item": "repo/4" }));
    assert_eq!(s.sel, "repo/4");
    assert!(s.ask.as_ref().is_some_and(|a| a.q.starts_with("Remove")));
}
#[test]
fn the_help_menu_is_an_overlay_whose_lines_are_pickable() {
    let mut s = board();
    typed(&mut s, "?");
    assert!(s.menu.is_some(), "? opens the menu");
    let v = view(&s);
    snap("menu", &v);
    let menu = node(&v["layer"], "menu");
    assert_eq!(menu["p"]["modal"], true);
    let rows = node(menu, "table")["p"]["rows"].as_array().unwrap().clone();
    let first = rows.iter().find(|r| r["id"].as_str().unwrap().starts_with("m:")).unwrap()["id"].as_str().unwrap().to_string();
    events(&mut s, json!({ "ev": "select", "id": "layer.menu.table", "item": first }));
    assert!(s.menu.as_ref().unwrap().at >= 0, "a click on a line picks it");
    events(&mut s, json!({ "ev": "action", "id": "layer.menu.k:back", "act": "k:back" }));
    assert!(s.menu.is_none(), "close closes it");
}
#[test]
fn the_dock_editor_holds_the_text_the_caret_and_a_picture_as_a_chip() {
    let mut s = board();
    let png = std::env::temp_dir().join("tw-view-pic.png");
    std::fs::write(&png, b"x").unwrap();
    typed(&mut s, "look at ");
    update(&mut s, Event::Paste(png.display().to_string()));
    typed(&mut s, "now");
    let v = view(&s);
    snap("dock_chip", &v["dock"]);
    let ed = node(&v["dock"], "draft");
    assert_eq!(ed["p"]["text"], "look at [Image 1] now");
    assert_eq!(ed["p"]["cursor"], 21);
    assert_eq!(ed["p"]["decor"][0]["from"], 8);
    assert_eq!(ed["p"]["decor"][0]["to"], 17);
    // Sent as the path, as v1.0.0 sends it.
    assert!(s.value().contains("tw-view-pic.png"));
}
#[test]
fn enter_adds_a_task_from_the_dock_and_the_box_empties() {
    let mut s = board();
    typed(&mut s, "write the notes");
    let fx = key(&mut s, "enter");
    assert!(fx.iter().any(|f| matches!(f, Effect::Run(crate::board::job::Job::Add { text, .. }) if text == "write the notes")), "{fx:?}");
    assert!(s.value().is_empty());
}
#[test]
fn the_settings_page_lists_rows_and_a_click_picks_one() {
    let mut s = board();
    let mut r = (*s.items.iter().find(|r| r.s("id") == "repo/3").unwrap().clone()).clone();
    r.insert("snap".into(), json!({ "settings": [
        { "name": "worker.agent", "kind": "work", "value": "omp", "own": false, "from": "built in", "note": "" },
        { "name": "review.rounds", "kind": "work", "value": 5, "own": true, "from": "task", "note": "" },
        { "name": "merge.by", "kind": "work", "value": "you", "own": false, "from": "built in", "note": "" } ] }));
    s.data.items = s.data.items.iter().map(|x| if x.s("id") == "repo/3" { Rec::new(r.clone()) } else { x.clone() }).collect();
    relist(&mut s);
    s.sel = "repo/3".into();
    key(&mut s, "ctrl+e");
    assert!(s.editing.is_some());
    let v = view(&s);
    snap("settings", &v);
    let rows = node(&v["main"], "table")["p"]["rows"].as_array().unwrap().len();
    assert_eq!(rows, 3);
    events(&mut s, json!({ "ev": "select", "id": "main.table", "item": "set:2" }));
    assert_eq!(s.editing.as_ref().unwrap().at, 2);
    assert_eq!(node(&view(&s)["main"], "table")["p"]["selected"], "set:2");
}
#[test]
fn the_archive_has_its_own_header_and_no_tabs() {
    let mut s = board();
    key(&mut s, "alt+a");
    assert!(s.archive_view);
    let v = view(&s);
    assert!(!has(&v["main"], "tabs"));
    snap("archive", &v);
}
#[test]
fn the_title_and_the_inbox_say_what_waits_for_you() {
    let s = board();
    let (title, status) = super::summary(&s);
    assert_eq!(title, "Wingman (2)");
    assert_eq!(status["state"], "blocked");
}

/// Every click action of a node, wherever the view has one.
fn clicks<'a>(v: &'a Value, out: &mut Vec<&'a str>) {
    if let Some(a) = v.pointer("/p/actions/click").and_then(|a| a.as_str()) { out.push(a); }
    for c in v.get("c").and_then(|c| c.as_array()).into_iter().flatten() { clicks(c, out); }
}
#[test]
fn every_button_in_every_state_names_a_key_of_the_board() {
    let mut s = board();
    let mut all: Vec<Value> = vec![view(&s)];
    events(&mut s, json!({ "ev": "action", "act": "k:yes" }));
    all.push(view(&s));
    key(&mut s, "escape");
    typed(&mut s, "?");
    all.push(view(&s));
    key(&mut s, "escape");
    key(&mut s, "alt+t");
    all.push(view(&s));
    key(&mut s, "alt+t");
    key(&mut s, "ctrl+e");
    all.push(view(&s));
    for v in all {
        let mut found = vec![];
        for region in ["main", "dock", "layer"] { if let Some(r) = v.get(region) { clicks(r, &mut found); } }
        assert!(!found.is_empty());
        for act in found { assert!(super::input::action_key(act).is_some(), "the button `{act}` is no key of the board's"); }
    }
}

// ---- the coordinators: the dock is the quick-ask ----------------------------------------------------------------------
fn ran(fx: &[Effect]) -> Vec<crate::board::job::Job> { fx.iter().filter_map(|f| if let Effect::Run(j) = f { Some(j.clone()) } else { None }).collect() }
fn line(to: &str, state: &str, said: &str) -> crate::board::data::CoLine { crate::board::data::CoLine { to: to.into(), name: if to.is_empty() { "Coordinator".into() } else { "repo coordinator".into() }, state: state.into(), said: said.into(), ..Default::default() } }

#[test]
fn enter_asks_the_coordinator_with_where_you_were_and_ctrl_s_asks_it_to_start_what_it_adds() {
    use crate::board::job::Job;
    let mut s = board();
    s.data.ready = true;
    s.data.repo_root = "/work/repo".into();
    typed(&mut s, "build a login page");
    let fx = key(&mut s, "enter");
    assert_eq!(ran(&fx), vec![Job::Ask { to: String::new(), cwd: "/work/repo".into(), text: "build a login page".into(), delegate: false, about: "repo/2".into() }], "the selected task is what 'it' means");
    assert!(s.value().is_empty());
    typed(&mut s, "and start it");
    let fx = key(&mut s, "ctrl+s");
    assert_eq!(ran(&fx), vec![Job::Ask { to: String::new(), cwd: "/work/repo".into(), text: "and start it".into(), delegate: true, about: "repo/2".into() }]);
    // nothing selected but the top row: no task is meant
    s.sel = crate::board::update::heads::machine_id();
    relist(&mut s);
    typed(&mut s, "what is waiting");
    let fx = key(&mut s, "enter");
    assert_eq!(ran(&fx), vec![Job::Ask { to: String::new(), cwd: "/work/repo".into(), text: "what is waiting".into(), delegate: false, about: String::new() }]);
}

#[test]
fn with_no_coordinator_on_the_words_are_a_new_task() {
    use crate::board::job::Job;
    let mut s = board();
    s.data.ready = false;
    typed(&mut s, "write the notes");
    assert!(matches!(ran(&key(&mut s, "enter")).as_slice(), [Job::Add { delegate: false, .. }]));
    typed(&mut s, "and start it");
    assert!(matches!(ran(&key(&mut s, "ctrl+s")).as_slice(), [Job::Add { delegate: true, .. }]));
    assert!(view(&s)["dock"].to_string().contains("New task"), "the box says what it is for");
}

#[test]
fn space_on_a_projects_heading_talks_to_its_coordinator_follows_the_headings_and_goes_back_to_the_top() {
    use crate::board::job::Job;
    let mut s = board();
    s.data.ready = true;
    s.by_repo = true;
    relist(&mut s);
    s.sel = "head:repo\trepo".into();
    relist(&mut s);
    assert_eq!(s.ask_to, "");
    update(&mut s, Event::Key(Press::char(' ')));
    assert_eq!(s.ask_to, "project:repo");
    typed(&mut s, "how is the login");
    let jobs = ran(&key(&mut s, "enter"));
    assert!(matches!(jobs.as_slice(), [Job::Ask { to, .. }] if to == "project:repo"), "{jobs:?}");
    // alt+o goes into its agent
    assert_eq!(ran(&key(&mut s, "alt+o")), vec![Job::OpenCoordinator { to: "project:repo".into() }]);
    // the machine's own row is the top-level Coordinator
    s.sel = crate::board::update::heads::machine_id();
    relist(&mut s);
    assert_eq!(ran(&key(&mut s, "alt+o")), vec![Job::OpenCoordinator { to: String::new() }]);
    assert_eq!(s.ask_to, "", "the chat follows the selection from heading to heading");
    // space again on a project's heading goes back
    s.sel = "head:repo\trepo".into();
    relist(&mut s);
    update(&mut s, Event::Key(Press::char(' ')));
    assert_eq!(s.ask_to, "project:repo");
    update(&mut s, Event::Key(Press::char(' ')));
    assert_eq!(s.ask_to, "");
}

#[test]
fn the_dock_shows_who_the_box_talks_to_and_its_latest_message_until_the_chat_key_hides_it() {
    let mut s = board();
    s.data.ready = true;
    s.data.coords = vec![line("", "idle", "Added repo/6 and started an agent on it."), line("project:repo", "working", "")];
    let v = view(&s);
    let said = node(&v["dock"], "chat-said");
    assert!(said.to_string().contains("Added repo/6 and started an agent on it."), "{said}");
    assert!(node(&v["dock"], "chat-head").to_string().contains("Coordinator"));
    assert!(node(&v["dock"], "draft")["p"]["placeholder"].as_str().unwrap().starts_with("Ask the Coordinator"));
    // what you sent stands in its place until it answers
    s.data.coords[0].sent = "also dark mode".into();
    assert!(node(&view(&s)["dock"], "chat-said").to_string().contains("You: also dark mode"));
    // a message that asks you stands out, an error says why
    s.data.coords[0].sent.clear(); s.data.coords[0].asks = "Want me to retry #11?".into();
    assert!(node(&view(&s)["dock"], "chat-said").to_string().contains("Want me to retry #11?"));
    s.data.coords[0].error = "it could not be started".into();
    assert!(node(&view(&s)["dock"], "chat-said").to_string().contains("it could not be started"));
    // alt+c hides it
    key(&mut s, "alt+c");
    assert!(!has(&view(&s)["dock"], "chat-said"));
    // the heading's card says how the coordinator stands
    s.chat_open = true;
    s.sel = crate::board::update::heads::machine_id();
    relist(&mut s);
    s.side = true;
    assert!(has(&view(&s)["main"], "coordinator-part"));
    // and a task's agent is addressed after space: the coordinator's chat steps aside
    s.sel = "repo/3".into();
    relist(&mut s);
    update(&mut s, Event::Key(Press::char(' ')));
    assert!(s.reply);
    assert!(!has(&view(&s)["dock"], "chat-head"));
}

#[test]
fn a_row_that_waits_for_you_says_what_to_press_and_a_question_has_its_key() {
    let mut s = board();
    let v = view(&s);
    let table = node(&v["main"], "table");
    let row = |id: &str| table["p"]["rows"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap().clone();
    let says = |id: &str| row(id)["cells"]["says"].to_string();
    assert!(says("repo/2").contains("Approve") && says("repo/2").contains("ctrl+l"), "the row to approve names its key: {}", says("repo/2"));
    assert!(!says("repo/3").contains("ctrl+"), "a working row names no key: {}", says("repo/3"));
    // A question gets "Answer it", on the key that talks to its agent, in the card and the row's menu.
    s.sel = "repo/1".into();
    s.data.items = s.data.items.iter().map(|r| { let mut o = (**r).clone(); if o.s("id") == "repo/1" { o.insert("agent".into(), json!(true)); } crate::board::state::Rec::new(o) }).collect();
    relist(&mut s);
    let acts = super::acts::acts(&s, s.current().unwrap());
    assert_eq!(acts.first().map(|a| a.label.as_str()), Some("Answer it"));
    assert_eq!(acts[0].press(), super::input::press_k(crate::board::keys::K::Talk));
    // With words in the box a click on it would type a space, so the action is not offered.
    typed(&mut s, "hi");
    assert!(super::acts::acts(&s, s.current().unwrap()).iter().all(|a| a.label != "Answer it"));
}
