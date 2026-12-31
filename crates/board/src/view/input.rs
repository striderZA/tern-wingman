//! What Tern sends the board block, as what the board's state reads: a key as a `Press`, a paste as text, a button or a
//! row menu action as the key it stands for (so a click and a key do the same), a row picked as the selection, a tab as the
//! filter. Nothing here decides what a key does: it only turns Tern's words into the update's events.
use crate::board::keys::{by_name, entry, Press, K};
use crate::board::state::State;
use crate::board::update::Event;
use crate::json::*;
use super::acts;

/// The key as a press. A character with no ctrl, alt or meta is typed (`ch`); anything else is a chord such as `ctrl+s`.
/// A paste is not a press: the caller takes its text.
pub fn press(key: &Value) -> Option<Press> {
    let name = key.s("name");
    if name.is_empty() || name == "paste" { return None; }
    // Tern's primary modifier arrives as `meta` from its scripted window (and a Cmd key), `ctrl` from a keyboard: the
    // board's chords are ctrl's either way.
    let held = |k: &str| key.b(k) || (k == "ctrl" && key.b("meta"));
    let text = key.s("text");
    let single = text.chars().next().filter(|_| text.chars().count() == 1 && !held("ctrl") && !held("alt") && !held("meta"));
    if let Some(c) = single {
        if c != '\r' && c != '\n' && c != '\t' { return Some(Press::char(c)); }
    }
    let mut chord: Vec<&str> = vec![];
    for (m, w) in [("ctrl", "ctrl"), ("alt", "alt"), ("shift", "shift")] { if held(m) { chord.push(w); } }
    // Tern names Enter and Tab `enter`/`tab`, but a keypad key reports the character it stands for (`\r`, `\t`) or a
    // keypad name; all of those are the same board keys.
    let named = match single {
        Some('\r' | '\n') => "enter",
        Some('\t') => "tab",
        _ => match name {
            "escape" | "esc" => "escape",
            "page_up" => "pageUp",
            "page_down" => "pageDown",
            "space" => " ",
            "enter" | "return" | "KPEnter" | "kp_enter" | "numpad_enter" => "enter",
            "tab" | "KPTab" | "kp_tab" | "numpad_tab" => "tab",
            n => n,
        },
    };
    chord.push(named);
    Some(Press::chord(&chord.join("+")))
}
pub fn pasted(key: &Value) -> Option<String> { (key.s("name") == "paste").then(|| key.t("text")).filter(|t| !t.is_empty()) }
/// The press of a key of the board's key table: its chord, or the character it is typed as (`?`, `y`, space).
pub fn press_k(k: K) -> Press {
    let e = entry(k);
    match (crate::board::keys::chord(k), e.raw.first()) {
        (c, _) if !c.is_empty() => Press::chord(&c),
        (_, Some(r)) => r.chars().next().map(Press::char).unwrap_or_else(|| Press::chord("escape")),
        _ => Press::chord("escape"),
    }
}
/// A button's action: `k:<key name>` is that key, `back` is esc.
pub(crate) fn action_key(act: &str) -> Option<Press> {
    if act == "back" { return Some(press_k(K::Back)); }
    act.strip_prefix("k:").and_then(by_name).map(|k| press_k(k.id))
}
/// What a menu entry of an automation's row stands for.
fn auto_label(label: &str) -> Option<K> { match label { "Turn on" | "Turn off" => Some(K::Talk), "Fire now" => Some(K::Delegate), "Whole automation" => Some(K::Panel), "Remove" => Some(K::Stop), _ => None } }
/// A user event of the block's nodes as the events of the update.
pub fn from_event(s: &State, ev: &Value) -> Vec<Event> {
    let item = || { let i = ev.s("item"); if i.is_empty() { ev.t("value") } else { i.to_string() } };
    let pages = s.menu.is_some() || (s.editing.is_some() && (s.full || s.auto_open)) || s.auto_open || !crate::board::update::skills::shown(s).is_empty();
    match ev.s("ev") {
        "select" | "activate" => {
            let id = item();
            let go = ev.s("ev") == "activate";
            if let Some(n) = id.strip_prefix("show:").and_then(|n| n.parse().ok()) { return vec![Event::Show(n)]; }
            if pages || ["m:", "set:", "fire:", "skill:"].iter().any(|p| id.starts_with(p)) {
                let mut v = vec![Event::At(id)];
                if go { v.push(Event::Key(press_k(K::Enter))); }
                return v;
            }
            if let Some(n) = id.strip_prefix("note:").and_then(|n| n.parse::<usize>().ok()) {
                let text = s.rows.get(n).and_then(|r| if let crate::board::state::Row::Note(t) = r { Some(t.as_str()) } else { None }).unwrap_or("");
                return if text.contains("done") { vec![Event::Key(press_k(K::AllDone))] } else { vec![] };
            }
            vec![if go { Event::Activate(id) } else { Event::Pick(id) }]
        }
        "action" => {
            let act = ev.s("act");
            if let Some(p) = action_key(act) { return vec![Event::Key(p)]; }
            let id = ev.s("item");
            if id.is_empty() { return vec![]; }
            // A row's menu: the row is picked, then its entry does what its key does.
            if let Some(a) = s.autos.iter().find(|a| a.s("row") == id) {
                let _ = a;
                return auto_label(act).map(|k| vec![Event::Pick(id.to_string()), Event::Key(press_k(k))]).unwrap_or_default();
            }
            let Some(r) = s.items.iter().find(|r| r.s("id") == id) else { return vec![] };
            acts::press_of(s, r, act).map(|p| vec![Event::Pick(id.to_string()), Event::Key(p)]).unwrap_or_default()
        }
        _ => vec![],
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primary_modifier_from_tern_is_ctrl() {
        // The payloads the plugin logged for the scratch window's `key Ctrl+s` and a typed `j`.
        let ctrl_s = json!({ "alt": false, "ctrl": false, "meta": true, "name": "s", "shift": false });
        assert_eq!(press(&ctrl_s), Some(Press::chord("ctrl+s")));
        let j = json!({ "alt": false, "ctrl": false, "meta": false, "name": "j", "shift": false, "text": "j" });
        assert_eq!(press(&j), Some(Press::char('j')));
    }
    #[test]
    fn a_key_name_is_the_press_of_its_key() {
        crate::view::tests::home();
        assert_eq!(action_key("k:delegate"), Some(Press::chord("ctrl+s")));
        assert_eq!(action_key("k:menu"), Some(Press::char('?')));
        assert_eq!(action_key("k:sayYes"), Some(Press::char('y')));
        assert_eq!(action_key("back"), Some(Press::chord("escape")));
        assert_eq!(action_key("nothing"), None);
    }
    #[test]
    fn a_space_is_a_typed_character() {
        let space = json!({ "name": "space", "text": " ", "ctrl": false, "alt": false, "shift": false, "meta": false });
        assert_eq!(press(&space), Some(Press::char(' ')));
    }
    #[test]
    fn keypad_enter_and_tab_are_the_same_named_keys() {
        for e in [
            json!({ "name": "\r", "text": "\r", "ctrl": false, "alt": false, "shift": false, "meta": false }),
            json!({ "name": "KPEnter", "ctrl": false, "alt": false, "shift": false, "meta": false }),
            json!({ "name": "enter", "text": "\n", "ctrl": false, "alt": false, "shift": false, "meta": false }),
        ] {
            assert_eq!(press(&e), Some(Press::chord("enter")), "{e}");
        }
        for e in [
            json!({ "name": "\t", "text": "\t", "ctrl": false, "alt": false, "shift": false, "meta": false }),
            json!({ "name": "KPTab", "ctrl": false, "alt": false, "shift": false, "meta": false }),
        ] {
            assert_eq!(press(&e), Some(Press::chord("tab")), "{e}");
        }
        let shift_enter = json!({ "name": "enter", "ctrl": false, "alt": false, "shift": true, "meta": false });
        assert_eq!(press(&shift_enter), Some(Press::chord("shift+enter")));
    }
}
