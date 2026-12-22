//! The overlays of the layer: the `?` menu (every key, each pickable line doing what its key does), the question that waits
//! for a yes, the text to paste by hand, and the skills list over the box. They are Tern's overlays: they take no key of their
//! own (the update's key handler does), a click outside closes the one that can be closed, and each says its keys on its buttons.
use super::{button, muted};
use crate::board::keys::{key_name, pair, say, GROUPS, KEYS};
use crate::board::state::State;
use crate::board::tags::name_say;
use crate::board::update::{autos::auto_help, menu::items, skills};
use crate::json::*;
use tern_sdk::ui::{self, Anchor, Column, Node, TableRow};

pub fn ask(s: &State) -> Option<Node<()>> {
    let a = s.ask.as_ref()?;
    let label = |k: &str, d: &str| a.keys.iter().find(|(n, _)| *n == k).map(|(_, w)| w.clone()).unwrap_or_else(|| d.to_string());
    let foot = ui::row().key("foot").gap("sm").justify("end")
        .child(button(&capital(&label("sayNo", "No")), "k:sayNo", "quiet", "n"))
        .child(button(&capital(&label("sayYes", "Yes")), "k:sayYes", if a.danger { "danger" } else { "primary" }, "y"));
    let mut o = ui::overlay().key("ask").head(a.q.clone()).modal(true).size(ui::OverlaySize::Sm).prop("actions", json!({ "outside": "k:sayNo" }));
    if !a.detail.is_empty() { o = o.child(ui::text(a.detail.clone()).key("detail")); }
    if a.nudge { o = o.child(ui::text(ui::span(format!("{} answers yes, {} or {} no. {} never confirms.", key_name("sayYes"), key_name("sayNo"), key_name("back"), key_name("enter"))).style("warning")).key("nudge")); }
    Some(o.foot(foot).into())
}
fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
pub fn menu(s: &State) -> Option<Node<()>> {
    let m = s.menu.as_ref()?;
    let list = items(s);
    let r = s.current().cloned();
    let auto = s.auto().cloned();
    let who = match (&r, &auto) { (Some(r), _) => format!("for {}", name_say(r, &s.data.keys, 40)), (None, Some(a)) => format!("for the automation \"{}\"", a.s("name")), _ => String::new() };
    let mut t = ui::table().key("table").selectable(true)
        .col(Column::new("key", "Key").mono(true).priority(9.0))
        .col(Column::new("does", "Does").grow(1.0).priority(9.0));
    let mut n = 0usize;
    for (group, gname) in GROUPS {
        t = t.row(TableRow::new(format!("g:{group}")).cell("key", ui::span(gname).style("strong")).disabled(true));
        if group == "plain" {
            for k in KEYS.iter().filter(|k| k.group == Some("plain") && k.help.is_some()) {
                t = t.row(TableRow::new(format!("p:{}", k.name)).cell("key", pair(k.id)).cell("does", muted(say(auto.as_ref().and(auto_help(k.id)).unwrap_or(k.help.unwrap())))).disabled(true));
            }
            t = t.row(TableRow::new("p:skill").cell("key", "/").cell("does", muted("typed first: pick a skill of whom you talk to")).disabled(true));
        }
        for (i, it) in list.iter().enumerate() {
            if it.group != group { continue; }
            t = t.row(TableRow::new(format!("m:{i}")).cell("key", it.key.clone()).cell("does", it.label.clone()));
            n += 1;
        }
    }
    let _ = n;
    if m.at >= 0 { t = t.selected(format!("m:{}", m.at)); }
    let marks = [("◐", "an agent works"), ("◑", "its reviewer works"), ("◇", "the board's own step: it checks, waits for GitHub, merges"), ("◷", "queued: it waits for a free slot or for other tasks"), ("◆", "ready to approve"), ("✓", "done"), ("○", "to do"), ("?", "asks you"), ("!", "asks for your OK"), ("@", "needs a login"), ("✗", "went wrong")];
    let mut legend = ui::kv().key("marks");
    for (m, w) in marks { legend = legend.item(m, ui::span(w)); }
    legend = legend.item("R#2", ui::span("the review it is on or last had")).item("PR#16", ui::span("its pull request: green when its checks pass, red when they fail"));
    Some(ui::overlay().key("menu").head(format!("Menu {who}")).modal(true).size(ui::OverlaySize::Lg).prop("actions", json!({ "outside": "k:back" }))
        .child(t)
        .child(ui::text(ui::span("On a row").style("strong")).key("marks-head"))
        .child(legend)
        .end(ui::row().key("end").gap("sm").child(button("Press it", "k:enter", "primary", "enter")).child(button("Close", "k:back", "quiet", "esc")))
        .into())
}
pub fn paste(s: &State) -> Option<Node<()>> {
    if s.paste_text.is_empty() { return None; }
    Some(ui::overlay().key("paste").head("Paste this yourself").modal(true).size(ui::OverlaySize::Lg).prop("actions", json!({ "outside": "k:back" }))
        .child(ui::code(s.paste_text.clone()).key("text"))
        .foot(ui::row().key("foot").justify("end").child(button("Done", "k:back", "primary", "esc"))).into())
}
pub fn skills_list(s: &State) -> Option<Node<()>> {
    let list = skills::shown(s);
    if list.is_empty() { return None; }
    let at = skills::picked(s, list.len());
    let mut t = ui::table().key("table").selectable(true).selected(format!("skill:{at}"))
        .col(Column::new("typed", "Skill").mono(true).priority(9.0)).col(Column::new("about", "").grow(1.0).priority(5.0));
    for (i, k) in list.iter().enumerate() { t = t.row(TableRow::new(format!("skill:{i}")).cell("typed", k.typed.clone()).cell("about", muted(k.about.clone()))); }
    Some(ui::overlay().key("skills").head("Skills").anchor(Anchor::Bottom).size(ui::OverlaySize::Md).child(t).into())
}
/// The layer: whichever overlays this moment has.
pub fn layer(s: &State) -> Option<Node<()>> {
    let parts: Vec<Node<()>> = [ask(s), menu(s), paste(s), skills_list(s)].into_iter().flatten().collect();
    if parts.is_empty() { None } else { Some(ui::col().key("layer").children(parts).into()) }
}
