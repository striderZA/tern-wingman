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
pub mod sidebar;
mod overlay;
mod settings;
pub mod tone;

use crate::board::state::State;
use crate::json::*;
use crate::shown::states::group_of;
use tern_sdk::ui::{self, Actions, Extent, Node, View};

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
/// The width in columns from which the selected row's card stands beside the list; below it the card is under the list.
const ROOM: usize = 110;
/// The list and the selected row's card as the panes of a split that fills what the head leaves of the page: each pane scrolls
/// by itself, so neither pushes the other (or the dock) out of reach, and the handle between them can be dragged.
fn list_page(s: &State) -> Node<()> {
    let wide = s.input.layout_width + 8 >= ROOM;
    let card = if s.side { side(s) } else { None };
    let mut body = ui::split().key("body").variant(ui::SplitVariant::Gutter).grow(1.0);
    body = match card {
        Some(c) if wide => body.dir(ui::SplitDir::Row).sizes(vec![0.68, 0.32]).min(vec![Some(Extent::Ch(36.0)), Some(Extent::Ch(38.0))]).child(list::table(s)).child(c),
        Some(c) => body.dir(ui::SplitDir::Col).sizes(vec![0.6, 0.4]).min(vec![Some(Extent::Lines(6.0)), Some(Extent::Lines(8.0))]).child(list::table(s)).child(c),
        None => body.child(list::table(s)),
    };
    // The tabs count the same groups as the stats strip: in a narrow pane the strip gives its room to the list.
    let mut page = ui::col().key("page").gap("md").child(head::head(s));
    if wide { page = page.child(head::stats(s)); }
    if let Some(t) = head::tabs(s) { page = page.child(t); }
    if let Some(f) = head::find(s) { page = page.child(f); }
    page.child(body).into()
}
fn whole_page(s: &State) -> Node<()> {
    let back = ui::row().key("head").justify("between").align("center")
        .child(ui::text(tern_sdk::spans![ui::span("Task").style("title")]).key("title"))
        .child(ui::row().key("end").gap("sm").child(button("Settings", "k:settings", "quiet", "ctrl+e")).child(button("Back", "back", "primary", "esc")));
    let body = match (s.current(), detail::heading_card(s)) { (Some(r), _) => detail::card(s, r, true), (None, Some(h)) => h, _ => ui::text(muted("Nothing selected.")).into() };
    ui::col().key("page").gap("md").child(back).child(ui::split().key("whole").variant(ui::SplitVariant::Gutter).grow(1.0).child(body)).into()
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
mod menu_tests;
#[cfg(test)]
pub(crate) mod tests;
