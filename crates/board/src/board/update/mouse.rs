//! What a pointer does on Tern's nodes: a row picked is the selection, a heading picked folds or unfolds it, a row
//! activated (double click) opens the whole task or automation, a tab picked shows that filter. The wheel is Tern's own: its
//! table scrolls itself. While the box holds words, who they are for is locked: a click then selects nothing and the board
//! says why.
use super::Effect;
use crate::board::keys::{chord, K, Press};
use crate::board::state::{Mode, State};
use crate::json::*;
use crate::shown::ink::Ink;

fn locked(s: &State) -> bool { s.mode == Mode::New && !s.value().trim().is_empty() }
const LOCKED: &str = "Send or put away what you typed first: a click does not change who gets it.";
fn free(s: &State) -> bool { !(s.leaving || s.ask.is_some() || !s.paste_text.is_empty() || s.menu.is_some() || s.full || s.auto_open) }
/// A click on a row of the list selects it; on the selected one it does nothing more. On a heading it folds or unfolds it.
pub fn pick(s: &mut State, id: &str, fx: &mut Vec<Effect>) {
    if id.is_empty() || !free(s) { return; }
    if locked(s) { if id != s.sel { s.flash(LOCKED, Ink::Muted); } return; }
    s.stick.clear();
    if super::heads::is_head(id) { s.sel = id.to_string(); super::heads::toggle(s, id, fx); return super::list::sync_reply(s); }
    let known = s.items.iter().any(|r| r.s("id") == id) || s.autos.iter().any(|a| a.s("row") == id);
    if !known { return; }
    s.sel = id.to_string();
    super::list::relist(s);
    super::list::sync_reply(s);
}
/// A row's menu entry chosen: the row is selected, then its key does what it does on that row. The menu always acts
/// on the row it was opened for, even while the text box holds a draft or Find is open; those words stay in the box.
pub fn menu(s: &mut State, id: &str, k: K, fx: &mut Vec<Effect>) {
    if !free(s) { return; }
    let task = s.items.iter().find(|r| r.s("id") == id).cloned();
    let auto = s.autos.iter().any(|a| a.s("row") == id);
    if task.is_none() && !auto { return; }
    s.stick.clear();
    s.sel = id.to_string();
    super::list::relist(s);
    super::list::sync_reply(s);
    if auto { return super::autos::run_menu(s, k, fx); }
    if let Some(r) = task.as_deref() {
        super::keys::run_as(s, k, &Press::chord(&chord(k)), Some(r), fx);
    }
}
/// A double click: the row's whole page, or an automation opened.
pub fn open(s: &mut State, id: &str, fx: &mut Vec<Effect>) {
    if !free(s) || locked(s) { return; }
    if super::heads::is_head(id) { return; }
    pick(s, id, fx);
    if s.sel != id { return; }
    if let Some(a) = s.auto().cloned() { if !s.auto_open { let _ = a; super::autos::fold(s); } return; }
    super::actions::open_panel(s);
}
/// A click on a filter of the row of tabs shows it.
pub fn show(s: &mut State, n: usize, fx: &mut Vec<Effect>) {
    if s.leaving || s.ask.is_some() || !s.paste_text.is_empty() || s.menu.is_some() { return; }
    if locked(s) { return s.flash(LOCKED, Ink::Muted); }
    super::shows::set(s, n, fx);
}
/// A row of a page picked: the line of the `?` menu, the row of the settings page, the firing of an open automation, the skill
/// of the list over the box. Nothing is done until the key that does it.
pub fn at(s: &mut State, id: &str) {
    let n = |p: &str| id.strip_prefix(p).and_then(|n| n.parse::<usize>().ok());
    if let (Some(m), Some(n)) = (s.menu.as_mut(), n("m:")) { m.at = n as i64; m.follow = false; return; }
    if let (Some(n), Some(e)) = (n("set:"), s.editing.as_mut()) { if e.typing.is_empty() { e.at = n; } return; }
    if let Some(n) = n("fire:") { if s.auto_open { s.auto_at = n as i64; } return; }
    if let Some(n) = n("skill:") { s.skill_at = (s.value(), n); }
}
