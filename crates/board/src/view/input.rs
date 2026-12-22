//! What Tern sends the board block, as what the board's state reads: a key as a `Press`, a button or row menu action as the
//! key it stands for (so a click and a key do the same), a row's `select` as the selection.
use crate::board::keys::Press;
use crate::json::*;

/// The key as a press. A character with no ctrl, alt or meta is typed (`ch`); anything else is a chord such as `ctrl+s`.
/// A paste is not a press: the caller takes its text.
pub fn press(key: &Value) -> Option<Press> {
    let name = key.s("name");
    if name.is_empty() || name == "paste" { return None; }
    // Tern's primary modifier arrives as `meta` from its scripted window (and a Cmd key), `ctrl` from a keyboard: the
    // board's chords are ctrl's either way.
    let held = |k: &str| key.b(k) || (k == "ctrl" && key.b("meta"));
    if let Some(c) = key.s("text").chars().next().filter(|_| key.s("text").chars().count() == 1 && !held("ctrl") && !held("alt") && !held("meta")) { return Some(Press::char(c)); }
    let mut chord: Vec<&str> = vec![];
    for (m, w) in [("ctrl", "ctrl"), ("alt", "alt"), ("shift", "shift")] { if held(m) { chord.push(w); } }
    let named = match name { "escape" | "esc" => "escape", "page_up" => "pageUp", "page_down" => "pageDown", n => n };
    chord.push(named);
    Some(Press::chord(&chord.join("+")))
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
}
pub fn pasted(key: &Value) -> Option<String> { (key.s("name") == "paste").then(|| key.t("text")).filter(|t| !t.is_empty()) }
/// An action of a button or a row menu as the key of the board that does it.
pub fn action_press(act: &str) -> Option<Press> {
    Some(Press::chord(match act { "delegate" => "ctrl+s", "approve" => "ctrl+l", "stop" => "ctrl+x", "yes" => "y", "no" => "n", _ => return None }))
}
