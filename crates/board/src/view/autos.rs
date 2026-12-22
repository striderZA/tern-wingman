//! An automation: its row's words as a card beside the list, and its page (`alt+t`): what it is, when it fires, and its firings,
//! newest first, each with the task it made (a click goes to it).
use super::{button, muted};
use crate::board::state::State;
use crate::json::*;
use crate::shown::words::clean;
use tern_sdk::ui::{self, Column, Node, TableRow, Tone};

pub fn card(s: &State, a: &Obj) -> Node<()> {
    let w = a.at("rowNow");
    let mut kv = ui::kv().key("kv").item("State", ui::span(if a.b("on") { "on" } else { "off" })).item("Fires", ui::span(w.t("trigger"))).item("Repo", ui::span(w.t("repo")));
    kv = kv.item(w.s("lead").to_string(), ui::span(w.t("age"))).item("Last", ui::span(w.t("last")));
    if a.b("offWhy") { kv = kv.item("Off because", ui::span(a.t("offWhy"))); }
    let _ = s;
    ui::card().key("detail").tone(if a.b("on") { Tone::Accent } else { Tone::Muted }).head(clean(a.s("name"))).meta("automation")
        .end(button(if a.b("on") { "Turn off" } else { "Turn on" }, "k:talk", "quiet", "space"))
        .child(kv)
        .child(ui::row().key("bar").gap("sm").child(button("Fire now", "k:delegate", "primary", "ctrl+s")).child(button("Whole automation", "k:panel", "quiet", "alt+t")).child(button("Remove", "k:stop", "danger", "ctrl+x")))
        .into()
}
pub fn page(s: &State, a: &Obj) -> Node<()> {
    let firings = crate::board::update::autos::firings(a);
    let mut t = ui::table().key("table").selectable(true).empty("It has not fired yet.")
        .col(Column::new("when", "When").mono(true).priority(5.0))
        .col(Column::new("what", "Fired by").grow(1.0).priority(6.0))
        .col(Column::new("result", "Result").grow(2.0).priority(9.0));
    for (i, f) in firings.iter().take(20).enumerate() {
        let (when, what, _task, result) = crate::automations::show::firing_words(f, s.now);
        t = t.row(TableRow::new(format!("fire:{i}")).cell("when", when).cell("what", what).cell("result", result));
    }
    if let Ok(n) = usize::try_from(s.auto_at) { t = t.selected(format!("fire:{n}")); }
    let head = ui::row().key("head").justify("between").align("center")
        .child(ui::text(tern_sdk::spans![ui::span(clean(a.s("name"))).style("title"), muted(format!("  automation · {}", if a.b("on") { "on" } else { "off" }))]).key("title"))
        .child(ui::row().key("end").gap("sm").child(button("Settings", "k:settings", "quiet", "ctrl+e")).child(button("Back", "back", "primary", "esc")));
    ui::col().key("page").gap("md").child(head).child(card(s, a)).child(ui::text(ui::span("Firings").style("strong")).key("firings-head")).child(ui::col().key("list").grow(1.0).basis(0.0).child(t)).into()
}
