//! Direct tests of `update`: a State is built from data, events go in, and the state (and the effects) are asserted.
use super::{update, Effect, Event};
use crate::board::data::Data;
use crate::board::job::Job;
use crate::board::keys::Press;
use crate::board::state::{Ctx, Menu, Rec, State};
use crate::json::*;

/// A board with tasks `a`, `b`, `c` (none running, so a remove asks first), the first one selected.
fn board() -> State {
    // The update reads the board's settings: keep them in a scratch home, never the real one (the never_real guard).
    static HOME: std::sync::Once = std::sync::Once::new();
    HOME.call_once(|| {
        let home = std::env::temp_dir().join(format!("tw-board-test-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        // SAFETY: runs once, before any test in this process reads settings.
        unsafe {
            std::env::set_var("TERN_WINGMAN_HOME", &home);
            std::env::set_var("TERN_WINGMAN_DATA_DIR", home.join("data"));
            std::env::set_var("TERN_WINGMAN_CONFIG_DIR", home.join("config"));
        }
    });
    crate::clock::set(Some(1_000_000));
    let items = ["a", "b", "c"].iter().map(|id| Rec::new(obj(json!({ "id": format!("repo/{id}"), "title": format!("task {id}"), "state": "idle", "stage": "todo" })))).collect();
    let mut s = State::new(Ctx::default(), Data { items, loaded: true, ..Default::default() });
    super::list::relist(&mut s);
    s.sel = "repo/a".into();
    s
}
fn key(s: &mut State, p: Press) -> Vec<Effect> { update(s, Event::Key(p)) }
fn chord(s: &mut State, c: &str) -> Vec<Effect> { key(s, Press::chord(c)) }

#[test]
fn update_down_and_up_move_the_selection_and_clamp_at_the_ends() {
    let mut s = board();
    let ids = s.steps.clone();
    assert!(ids.len() >= 3, "all three tasks are on the list: {ids:?}");
    let (first, last) = (ids[0].clone(), ids[ids.len() - 1].clone());
    s.sel = first.clone();
    chord(&mut s, "up");
    assert_eq!(s.sel, first, "up at the top stays on the first row");
    for _ in 0..ids.len() + 2 { chord(&mut s, "down"); }
    assert_eq!(s.sel, last, "down past the bottom stays on the last row");
    chord(&mut s, "up");
    assert_eq!(s.sel, ids[ids.len() - 2], "up moves one row back");
}

#[test]
fn update_stop_on_an_idle_task_asks_to_remove_and_n_keeps_it() {
    let mut s = board();
    let fx = chord(&mut s, "ctrl+x");
    assert!(fx.is_empty(), "asking runs nothing: {fx:?}");
    let ask = s.ask.clone().expect("a question is open");
    assert!(ask.q.starts_with("Remove"), "the question names the removal: {}", ask.q);
    assert_eq!(ask.yes, Job::Clear { id: "repo/a".into(), name: "\"task a\"".into() });
    assert!(s.pending.is_empty(), "nothing is under way before yes");

    let fx = key(&mut s, Press::char('n'));
    assert!(fx.is_empty(), "no answers nothing: {fx:?}");
    assert!(s.ask.is_none(), "no closes the question");
    assert!(s.pending.is_empty(), "the row shows nothing under way");
    assert_eq!(s.items.len(), 3, "the task stays");
    assert_eq!(s.items[0].s("id"), "repo/a");
}

#[test]
fn update_y_confirms_the_removal_and_marks_its_row_under_way() {
    let mut s = board();
    chord(&mut s, "ctrl+x");
    let fx = key(&mut s, Press::char('y'));
    assert!(s.ask.is_none(), "yes closes the question");
    assert_eq!(fx, vec![Effect::Run(Job::Clear { id: "repo/a".into(), name: "\"task a\"".into() })]);
    let p = s.pending.get("repo/a").expect("the row says what is under way");
    assert_eq!(p.word, "Removing…");
    assert_eq!(p.kind, "Clear");
}

#[test]
fn update_question_ignores_enter_and_other_keys_but_keeps_asking() {
    let mut s = board();
    chord(&mut s, "ctrl+x");
    let fx = chord(&mut s, "enter");
    assert!(fx.is_empty());
    assert!(s.ask.is_some(), "enter never confirms");
    assert!(s.ask.as_ref().unwrap().nudge, "any other key says which keys answer");
}

#[test]
fn update_menu_opens_on_question_mark_and_closes_on_esc() {
    let mut s = board();
    assert!(s.menu.is_none());
    key(&mut s, Press::char('?'));
    let m: &Menu = s.menu.as_ref().expect("the menu opens");
    assert_eq!(m.at, -1, "no line is picked when it opens");
    chord(&mut s, "down");
    assert_eq!(s.menu.as_ref().unwrap().at, 0, "down picks the first line");
    chord(&mut s, "escape");
    assert!(s.menu.is_none(), "esc closes the menu");
}

#[test]
fn update_menu_closes_on_question_mark_again() {
    let mut s = board();
    key(&mut s, Press::char('?'));
    key(&mut s, Press::char('?'));
    assert!(s.menu.is_none());
}

#[test]
fn update_closing_hint_runs_out_on_a_tick() {
    let mut s = board();
    chord(&mut s, "ctrl+c");
    let (until, _) = s.closing.expect("the first ctrl+c shows how the board closes");
    update(&mut s, Event::Tick(until - 1));
    assert!(s.closing.is_some(), "still shown just before it runs out");
    let fx = update(&mut s, Event::Tick(until));
    assert!(s.closing.is_none(), "the hint is gone at its time");
    assert!(fx.is_empty());
}
