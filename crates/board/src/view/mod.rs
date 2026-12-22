//! The native view of the board: Tern's declarative nodes (`tern_sdk::ui`) built from the board's state, and their wire
//! form (`{main, dock, layer}` as JSON) sent to the plugin's board block, which hands it to Tern to draw. Nothing here
//! draws or lays out, and nothing decides: the tabs, the table, the cards, the stats strip, the editor and the overlays are kinds
//! Tern knows (and draws with its own kit, on its side of the boundary); what a click or a key does is the update's.
//! Every button names a key of the board (`k:<name>`), read back by `input.rs`.
pub mod acts;
mod autos;
mod detail;
mod dock;
mod head;
pub mod input;
mod list;
mod overlay;
mod settings;
pub mod tone;

use crate::board::state::State;
use crate::json::*;
use crate::shown::states::group_of;
use tern_sdk::ui::{self, Actions, Bound, Extent, Node, View};

/// A button that sends its action by name, with the key that does the same drawn on it.
pub(crate) fn button(label: &str, act: &str, variant: &str, key: &str) -> ui::Button<()> {
    let b = ui::button(label).key(act).variant(variant).actions(Actions::new().click(act));
    // The keycap is what the key table says for the key the button stands for, so a remapped key (`board.keys`) is drawn as it is
    // now pressed; `key` is only for a button that names no key.
    let named = if act == "back" { Some(crate::board::keys::K::Back) } else { act.strip_prefix("k:").and_then(crate::board::keys::by_name).map(|k| k.id) };
    let cap = named.map(crate::board::keys::name).unwrap_or_else(|| key.to_string());
    if cap.is_empty() { b } else { b.keys([cap]) }
}
pub(crate) fn muted(t: impl Into<String>) -> ui::Span { ui::span(t.into()).style("muted") }

/// What stands beside the list: the selected row's card.
fn side(s: &State) -> Option<Node<()>> {
    if let Some(r) = s.current() { return Some(detail::card(s, r, false)); }
    if let Some(a) = s.auto() { return Some(autos::card(s, a)); }
    detail::heading_card(s)
}
fn list_page(s: &State) -> Node<()> {
    // The card stands beside the list where there is room for both, and under it where there is not.
    let mut body = ui::row().key("body").align("stretch").gap("lg").wrap(true)
        .child(ui::col().key("list").gap("sm").grow(1.0).min(Bound::w(Extent::Ch(46.0))).child(list::table(s)));
    if s.side { if let Some(c) = side(s) { body = body.child(c); } }
    let mut page = ui::col().key("page").gap("md").child(head::head(s)).child(head::stats(s));
    if let Some(t) = head::tabs(s) { page = page.child(t); }
    if let Some(f) = head::find(s) { page = page.child(f); }
    page.child(body).into()
}
fn whole_page(s: &State) -> Node<()> {
    let back = ui::row().key("head").justify("between").align("center")
        .child(ui::text(tern_sdk::spans![ui::span("Task").style("title")]).key("title"))
        .child(ui::row().key("end").gap("sm").child(button("Settings", "k:settings", "quiet", "ctrl+e")).child(button("Back", "back", "primary", "esc")));
    let body = match (s.current(), detail::heading_card(s)) { (Some(r), _) => detail::card(s, r, true), (None, Some(h)) => h, _ => ui::text(muted("Nothing selected.")).into() };
    ui::col().key("page").gap("md").child(back).child(body).into()
}
fn main(s: &State) -> Node<()> {
    if s.editing.is_some() && (s.full || s.auto_open) { return settings::page(s); }
    if s.full { return whole_page(s); }
    if s.auto_open { if let Some(a) = s.auto() { return autos::page(s, a); } }
    list_page(s)
}
/// The whole board, in the wire form of a view: `{main, dock, layer}`.
pub fn view(s: &State) -> Value {
    let mut v: View<()> = View::new().main(main(s)).dock(dock::dock(s));
    if let Some(l) = overlay::layer(s) { v = v.layer(l); }
    let names = ["main", "dock", "layer"];
    Value::Object(v.regions().iter().zip(names).filter_map(|(n, name)| n.map(|n| (name.to_string(), n.to_json()))).collect())
}
/// The title of the block and what Tern's inbox is told of it.
pub fn summary(s: &State) -> (String, Value) {
    let live: Vec<&Obj> = s.data.items.iter().filter(|r| !r.b("archivedAt")).map(|r| &**r).collect();
    let n = |g: &str| live.iter().filter(|r| group_of(r) == g).count();
    let waiting = n("needs you") + n("ready to approve");
    let title = if waiting > 0 { format!("Wingman ({waiting})") } else { "Wingman".to_string() };
    let status = if waiting > 0 { json!({ "state": "blocked", "kind": "question", "msg": format!("{waiting} waiting for you") }) } else if n("working") > 0 { json!({ "state": "working", "msg": format!("{} working", n("working")) }) } else { Value::Null };
    (title, status)
}

#[cfg(test)]
mod tests;
