//! Your own chords for the board's keys (`board.keys`): checked against the keys' table, so that no two keys share a
//! chord and none takes the key that opens the board, and read by keys::is and every key's label. A pair that does not
//! hold is refused when it is set; one written by hand that does not hold is left out, and `show` says why.
use super::keys::{norm, Key, KEYS};
use crate::json::*;
use crate::store::settings::key_map::pairs;
use crate::store::settings::places::{yours, Mine};
use crate::store::settings::values::nearest;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

pub const SETTING: &str = "board.keys";
/// Tern's command that opens the Wingman board, and the chord the plugin declares for it.
const BOARD_COMMAND: &str = "plugin.wingman.board";
const PLUGIN_OPENER: &str = "ctrl+alt+w";
/// Each moved key's chords by its name, the one it is shown by first.
pub type Moved = BTreeMap<&'static str, Vec<String>>;

/// A plain letter counts in both cases, as the board's own letters do (`y` and `Y`).
fn chords_for(chord: &str) -> Vec<String> {
    let mut out = vec![chord.to_string()];
    if chord.len() == 1 && chord.chars().all(|c| c.is_ascii_lowercase()) { out.push(format!("shift+{chord}")); }
    out
}
fn typed_char(chord: &str) -> bool { let n = norm(chord); let key = n.trim_start_matches("shift+"); !n.contains("ctrl+") && !n.contains("alt+") && key.chars().count() == 1 }
/// The chords that press a key, moved or not, as norm spells them.
fn presses(k: &Key, moved: &Moved) -> Vec<String> {
    match moved.get(k.name) { Some(c) => c.iter().map(|c| norm(c)).collect(), None => k.keys.iter().map(|c| norm(c)).chain(k.raw.iter().map(|r| norm(&super::keys::Press::char(r.chars().next().unwrap_or(' ')).chord))).collect() }
}
/// The chords that open the board, as presses: Tern's prefixes, then the keys, and the message for each. `opener` is
/// (prefixes, key): no prefix for a plain chord; one or more when the board command starts with Tern's keymap prefix.
fn blocked(boards: &[(Vec<String>, String)]) -> Vec<(String, String)> {
    let mut out = vec![];
    for (first, key) in boards {
        if first.is_empty() { out.push((norm(key), format!("{key} opens the board"))); }
        else { for f in first { out.push((norm(f), format!("{f} is Tern's prefix, which the key that opens the board starts with (prefix+{key})"))); } }
    }
    out
}
fn board_bindings(binds: &Obj) -> Vec<(Vec<String>, String)> {
    let mut out = vec![];
    for (k, v) in binds {
        let names = match v {
            Value::String(s) => s.trim() == BOARD_COMMAND,
            Value::Array(a) => a.iter().any(|x| x.as_str().map(|s| s.trim() == BOARD_COMMAND).unwrap_or(false)),
            _ => false,
        };
        if !names { continue; }
        let parts: Vec<&str> = k.split('>').map(str::trim).filter(|s| !s.is_empty()).collect();
        match parts.as_slice() {
            [one] => out.push((vec![], norm(one))),
            [prefix, last, ..] => out.push((vec![norm(prefix)], norm(last))),
            [] => {}
        }
    }
    out
}
/// Tern's settings.json as it is on disk now: where it is and when it last changed.
fn tern_settings_file() -> PathBuf {
    if let Some(d) = std::env::var_os("TERN_CONFIG_DIR").filter(|v| !v.is_empty()) { return PathBuf::from(d).join("settings.json"); }
    #[cfg(windows)]
    {
        let base = std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| crate::store::files::user_home().join("AppData").join("Roaming"));
        base.join("Tern").join("settings.json")
    }
    #[cfg(target_os = "macos")]
    {
        crate::store::files::user_home().join("Library").join("Application Support").join("Tern").join("settings.json")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let base = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| crate::store::files::user_home().join(".config"));
        base.join("tern").join("settings.json")
    }
}
fn config_mark() -> String {
    let f = tern_settings_file();
    let mark = std::fs::metadata(&f).map(|m| { let (mt, mn) = crate::sys::mtime(&m); let (ct, cn) = crate::sys::ctime(&m); format!("{}|{}|{}|{}.{}|{}.{}", f.display(), crate::sys::file_key(&m).1, m.len(), mt, mn, ct, cn) }).unwrap_or_default();
    format!("{}|{mark}", f.display())
}
/// The board's openers from Tern's settings.json: every keybind for `plugin.wingman.board`, plus the plugin's own
/// `ctrl+alt+w` unless Tern's settings bind that chord to something else. A sequence blocks its prefix.
pub fn openers() -> Vec<(Vec<String>, String)> {
    let j: Option<Value> = std::fs::read_to_string(tern_settings_file()).ok().and_then(|t| serde_json::from_str(&t).ok());
    let mut out = vec![];
    let mut default_taken = false;
    if let Some(binds) = j.as_ref().and_then(|j| j.get("keybinds")).and_then(Value::as_object) {
        out.extend(board_bindings(binds));
        for (k, v) in binds {
            if norm(k.trim()) != norm(PLUGIN_OPENER) { continue; }
            let names = match v {
                Value::String(s) => s.trim() == BOARD_COMMAND,
                Value::Array(a) => a.iter().any(|x| x.as_str().map(|s| s.trim() == BOARD_COMMAND).unwrap_or(false)),
                _ => false,
            };
            if !names { default_taken = true; }
        }
    }
    if !default_taken && !out.iter().any(|(p, k)| p.is_empty() && *k == norm(PLUGIN_OPENER)) { out.push((vec![], norm(PLUGIN_OPENER))); }
    out
}
/// The value read: the keys it moves, and one sentence for each pair that does not count. `boards`: the chords that
/// open the board, where they are to be checked.
fn read_boards(v: &Value, boards: &[(Vec<String>, String)]) -> (Moved, Vec<String>) {
    let mut moved = Moved::new();
    let mut bad: Vec<String> = vec![];
    if text(v).is_empty() || text(v) == "none" { return (moved, bad); }
    let Ok(list) = pairs(v) else { return (moved, vec![format!("{SETTING} is not name=chord pairs")]) };
    let names: Vec<&str> = KEYS.iter().map(|k| k.name).collect();
    let mut said: BTreeMap<&'static str, String> = BTreeMap::new();
    for (name, chord) in &list {
        let Some(k) = KEYS.iter().find(|k| k.name.eq_ignore_ascii_case(name)) else {
            bad.push(format!("{name}={chord}: no key is called {name}.{}", nearest(name, &names).map(|n| format!(" Did you mean {n}?")).unwrap_or_default())); continue;
        };
        let Some(chord) = crate::store::settings::key_map::chord_of(chord) else { bad.push(format!("{name}={chord}: that is not a chord")); continue };
        if k.fixed { bad.push(format!("{}={chord}: {} is the text box's own key and cannot be moved", k.name, k.name)); continue; }
        if typed_char(&chord) && k.raw.is_empty() { bad.push(format!("{}={chord}: a plain {chord} is typed into the text box. Give it ctrl or alt", k.name)); continue; }
        if let Some((_, why)) = blocked(boards).into_iter().find(|(c, _)| chords_for(&chord).iter().any(|x| norm(x) == *c)) { bad.push(format!("{}={chord}: {why}", k.name)); continue; }
        said.insert(k.name, chord.clone());
        moved.insert(k.name, chords_for(&chord));
    }
    // Two keys on one chord: each moved key in it is left out, until no two share one (the built-in ones never do).
    loop {
        let mut clash: Option<(&'static str, String)> = None;
        'find: for k in KEYS.iter().filter(|k| moved.contains_key(k.name)) {
            for other in KEYS.iter().filter(|o| o.name != k.name) {
                let theirs = presses(other, &moved);
                if let Some(c) = presses(k, &moved).into_iter().find(|c| theirs.contains(c)) {
                    let mine = &said[k.name];
                    let why = match said.get(other.name).filter(|_| moved.contains_key(other.name)) {
                        Some(o) => format!("{}={mine}: {}={o} is the same chord. Give each key its own", k.name, other.name),
                        None => format!("{}={mine}: {} is {}'s key already. Move {} too, or choose another", k.name, if c == norm(mine) { mine.clone() } else { c.clone() }, other.name, other.name),
                    };
                    clash = Some((k.name, why));
                    break 'find;
                }
            }
        }
        let Some((name, why)) = clash else { break };
        moved.remove(name);
        bad.push(why);
    }
    (moved, bad)
}
/// The value read with one opener (for callers that check one chord themselves).
pub fn read(v: &Value, board: &Option<(Vec<String>, String)>) -> (Moved, Vec<String>) {
    let boards: Vec<(Vec<String>, String)> = board.iter().cloned().collect();
    read_boards(v, &boards)
}

thread_local! {
    static AS_BUILT: Cell<bool> = const { Cell::new(false) };
    static LAST: RefCell<Option<(Arc<Mine>, String, Rc<Moved>)>> = const { RefCell::new(None) };
}
/// The keys as they come, whatever you set: for the made pages (docs/keys.md keeps the built-in chords).
pub fn as_built<T>(f: impl FnOnce() -> T) -> T { let was = AS_BUILT.with(|b| b.replace(true)); let out = f(); AS_BUILT.with(|b| b.set(was)); out }
/// The keys your settings move, as `show` counts them (the key that opens the board included), read again only when
/// your settings or Tern's config changed.
fn now() -> Rc<Moved> {
    let (mine, mark) = (yours(), config_mark());
    if let Some(m) = LAST.with(|l| l.borrow().as_ref().filter(|(was, at, _)| Arc::ptr_eq(was, &mine) && *at == mark).map(|(_, _, m)| m.clone())) { return m; }
    let v = mine.you.get(SETTING).cloned().unwrap_or(Value::Null);
    let m = Rc::new(read_boards(&v, &openers()).0);
    LAST.with(|l| *l.borrow_mut() = Some((mine, mark, m.clone())));
    m
}
/// Your chords for the key with this name, where you moved it.
pub fn chords(name: &str) -> Option<Vec<String>> {
    if AS_BUILT.with(|b| b.get()) { return None; }
    now().get(name).cloned()
}
/// Why pairs of the value you have do not count, one sentence each (for `show`), checked against `boards`.
pub fn problems_with(boards: &[(Vec<String>, String)]) -> Vec<String> {
    let mine = yours();
    mine.you.get(SETTING).map(|v| read_boards(v, boards).1).unwrap_or_default().into_iter().map(|p| format!("{SETTING}: {p}")).collect()
}
/// Why pairs of the value you have do not count, one sentence each, for one opener.
pub fn problems(board: &Option<(Vec<String>, String)>) -> Vec<String> {
    let boards: Vec<(Vec<String>, String)> = board.iter().cloned().collect();
    problems_with(&boards)
}
/// A value about to be set: refused with every pair that would not count, checked against `boards`.
pub fn refusal_with(v: &Value, boards: &[(Vec<String>, String)]) -> Option<String> {
    let bad = read_boards(v, boards).1;
    (!bad.is_empty()).then(|| format!("{SETTING}: {}. Nothing was changed.", bad.join("; ")))
}
/// A value about to be set: refused with every pair that would not count, for one opener.
pub fn refusal(v: &Value, board: &Option<(Vec<String>, String)>) -> Option<String> {
    let boards: Vec<(Vec<String>, String)> = board.iter().cloned().collect();
    refusal_with(v, &boards)
}
