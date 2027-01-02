//! `board.keys`: invalid and clashing chords are refused when set, `show` reports the active overrides and the pairs
//! that did not count, and the Tern key that opens the board or its host prefix is taken into account. Board settings
//! are yours only, so the task and repo scopes are refused while global `set` works.
use crate::common;
use common::*;
use serde_json::{json, Value};
use tw_flow::actions::settings::{settings_command, Where};
use tw_flow::board::remap;
use tw_flow::store::settings::lookup::setting;
use tw_flow::store::settings::places::yours;

fn you() -> Where { Where { task: None, repo: None, automation: None, coord: None } }

fn set_keys(value: &str) -> tw_flow::err::Res<(Value, String)> {
    settings_command("set", &["set".into(), "board.keys".into()], &you(), Some(json!(value)))
}

fn show(scope: &Where) -> (Value, String) {
    settings_command("show", &["show".into()], scope, None).unwrap()
}

fn config() -> std::path::PathBuf { tw_flow::store::files::config_dir().join("config.json") }

fn tern_settings(w: &World, value: Value) {
    let dir = w.base.join("tern");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("settings.json"), value.to_string()).unwrap();
}

fn row<'a>(shown: &'a Value, name: &str) -> Option<&'a Value> {
    shown["settings"].as_array()?.iter().find(|r| r["name"] == json!(name))
}

#[test]
fn set_board_keys_refuses_unknown_names_fixed_keys_plain_characters_and_bad_chords_without_changing_your_settings() {
    let _w = bare_world();
    let before = std::fs::read(config()).unwrap();
    for (value, want) in [
        ("bogus=ctrl+g", "no key is called bogus"),
        ("newline=ctrl+j", "newline is the text box's own key and cannot be moved"),
        ("up=x", "a plain x is typed into the text box. Give it ctrl or alt"),
        ("menu=ctrl+ctrl+g", "is not a chord"),
    ] {
        let e = set_keys(value).unwrap_err().msg;
        assert!(e.contains(want), "{value}: {e}");
        assert_eq!(std::fs::read(config()).unwrap(), before, "{value}");
        assert_eq!(setting("board.keys", None), json!("none"), "{value}");
    }
}

#[test]
fn set_board_keys_refuses_clashes_between_moved_keys_and_with_built_in_chords() {
    let _w = bare_world();
    let e = set_keys("menu=ctrl+l").unwrap_err().msg;
    assert!(e.contains("menu=ctrl+l: ctrl+l is yes's key already"), "{e}");
    assert!(e.contains("Nothing was changed"), "{e}");
    let e = set_keys("menu=ctrl+g, chatMessage=ctrl+g").unwrap_err().msg;
    assert!(e.contains("is the same chord") && e.contains("ctrl+g"), "{e}");
    assert_eq!(setting("board.keys", None), json!("none"));
    // Moving both keys out of each other's way is accepted: the clash is in the value as a whole.
    set_keys("menu=ctrl+l, yes=ctrl+g").unwrap_or_else(|e| panic!("{}", e.msg));
    assert_eq!(setting("board.keys", None), json!("menu=ctrl+l, yes=ctrl+g"));
    assert_eq!(remap::chords("menu"), Some(vec!["ctrl+l".into()]));
    assert_eq!(remap::chords("yes"), Some(vec!["ctrl+g".into()]));
}

#[test]
fn set_board_keys_refuses_the_board_opener_and_the_host_prefix_of_a_remapped_opener() {
    let w = world();
    let e = set_keys("menu=ctrl+alt+w").unwrap_err().msg;
    assert!(e.contains("menu=ctrl+alt+w: ctrl+alt+w opens the board"), "{e}");
    assert_eq!(setting("board.keys", None), json!("none"));
    // Tern's settings can move the board command behind its own keymap prefix: that prefix never reaches the board.
    tern_settings(&w, json!({
        "keymap": "tmux",
        "keymap_prefix": "ctrl+a",
        "keybinds": { "ctrl+a>a": "plugin.wingman.board" }
    }));
    let e = set_keys("menu=ctrl+a").unwrap_err().msg;
    assert!(e.contains("menu=ctrl+a: ctrl+a is Tern's prefix, which the key that opens the board starts with (prefix+a)"), "{e}");
    // And a hand-written value behind that prefix is left out by the runtime too, with the same message in `show`.
    let mut cfg: Value = serde_json::from_str(&std::fs::read_to_string(config()).unwrap()).unwrap();
    cfg["board.keys"] = json!("chatMessage=ctrl+g, menu=ctrl+a");
    std::fs::write(config(), cfg.to_string()).unwrap();
    assert_eq!(remap::chords("menu"), None);
    assert_eq!(remap::chords("chatMessage"), Some(vec!["ctrl+g".into()]));
    let (shown, text) = show(&you());
    assert!(shown["problems"].as_array().unwrap().iter().any(|p| p.as_str().unwrap().contains("menu=ctrl+a: ctrl+a is Tern's prefix")), "{shown}");
    assert!(text.contains("Your keys not counted (the key keeps its own chord):"), "{text}");
}

#[test]
fn a_remapped_direct_board_opener_is_checked_by_set_show_and_the_runtime() {
    let w = world();
    tern_settings(&w, json!({ "keybinds": { "ctrl+b": "plugin.wingman.board" } }));
    let e = set_keys("menu=ctrl+b").unwrap_err().msg;
    assert!(e.contains("menu=ctrl+b: ctrl+b opens the board"), "{e}");
    // The plugin's own key is still bound unless Tern's settings take it away.
    let e = set_keys("menu=ctrl+alt+w").unwrap_err().msg;
    assert!(e.contains("menu=ctrl+alt+w: ctrl+alt+w opens the board"), "{e}");
    let mut cfg: Value = serde_json::from_str(&std::fs::read_to_string(config()).unwrap()).unwrap();
    cfg["board.keys"] = json!("menu=ctrl+b, chatMessage=ctrl+g");
    std::fs::write(config(), cfg.to_string()).unwrap();
    assert_eq!(remap::chords("menu"), None);
    assert_eq!(remap::chords("chatMessage"), Some(vec!["ctrl+g".into()]));
    let (shown, text) = show(&you());
    assert!(shown["problems"].as_array().unwrap().iter().any(|p| p.as_str().unwrap().contains("board.keys: menu=ctrl+b: ctrl+b opens the board")), "{shown}");
    assert!(text.contains("board.keys: menu=ctrl+b: ctrl+b opens the board"), "{text}");
}

#[test]
fn board_keys_are_yours_only_and_show_lists_the_active_overrides_in_each_scope() {
    let w = world();
    let id = w.add("One");
    let task_where = Where { task: Some(id), repo: None, automation: None, coord: None };
    let repo_where = Where { repo: Some("proj".into()), automation: None, coord: None, task: None };
    let e = settings_command("set", &["set".into(), "board.keys".into()], &task_where, Some(json!("menu=f1"))).unwrap_err().msg;
    assert!(e.contains("board.keys is a board setting: it is yours only and cannot be set on a task"), "{e}");
    let e = settings_command("set", &["set".into(), "board.keys".into()], &repo_where, Some(json!("menu=f1"))).unwrap_err().msg;
    assert!(e.contains("board.keys is a board setting: it is yours only and cannot be set for a repo"), "{e}");
    set_keys("chatMessage=ctrl+g, menu=f1").unwrap();
    let (shown, text) = show(&you());
    assert_eq!(row(&shown, "board.keys").unwrap()["value"], json!("chatMessage=ctrl+g, menu=f1"));
    assert!(text.contains("chatMessage=ctrl+g, menu=f1"), "{text}");
    assert!(shown["problems"].as_array().unwrap().is_empty(), "{shown}");
    // A task's show carries your enabled board keys from you; a repo's show has no board settings of its own.
    let (task_shown, task_text) = show(&task_where);
    assert_eq!(row(&task_shown, "board.keys").unwrap()["value"], json!("chatMessage=ctrl+g, menu=f1"));
    assert_eq!(row(&task_shown, "board.keys").unwrap()["from"], json!("you"));
    assert!(task_text.contains("chatMessage=ctrl+g, menu=f1"), "{task_text}");
    let (repo_shown, _) = show(&repo_where);
    assert!(row(&repo_shown, "board.keys").is_none(), "{repo_shown}");
}

#[test]
fn show_reports_keys_that_do_not_count_while_the_good_ones_stay_active() {
    let w = world();
    let mut cfg: Value = serde_json::from_str(&std::fs::read_to_string(config()).unwrap()).unwrap();
    cfg["board.keys"] = json!("chatMessage=ctrl+g, bogus=ctrl+h, menu=ctrl+alt+w");
    std::fs::write(config(), cfg.to_string()).unwrap();
    let (shown, text) = show(&you());
    let problems: Vec<&str> = shown["problems"].as_array().unwrap().iter().map(|p| p.as_str().unwrap()).collect();
    assert!(problems.iter().any(|p| p.contains("board.keys: bogus=ctrl+h: no key is called bogus")), "{problems:?}");
    assert!(problems.iter().any(|p| p.contains("board.keys: menu=ctrl+alt+w: ctrl+alt+w opens the board")), "{problems:?}");
    assert!(text.contains("Your keys not counted (the key keeps its own chord):"), "{text}");
    assert!(text.contains("board.keys: bogus=ctrl+h: no key is called bogus"), "{text}");
    assert!(text.contains("board.keys: menu=ctrl+alt+w: ctrl+alt+w opens the board"), "{text}");
    // The valid pair is active; the bad ones keep their built-in chords and do not break lookup.
    assert_eq!(remap::chords("chatMessage"), Some(vec!["ctrl+g".into()]));
    assert_eq!(remap::chords("menu"), None);
    assert_eq!(yours().you.get("board.keys"), Some(&json!("chatMessage=ctrl+g, bogus=ctrl+h, menu=ctrl+alt+w")));
    // The task and repo shows report the same global key problems, not silently drop them.
    let id = w.add("One");
    let task_where = Where { task: Some(id), repo: None, automation: None, coord: None };
    let repo_where = Where { repo: Some("proj".into()), automation: None, coord: None, task: None };
    for scope in [task_where, repo_where] {
        let (_, text) = show(&scope);
        assert!(text.contains("bogus=ctrl+h: no key is called bogus"), "{text}");
    }
}
