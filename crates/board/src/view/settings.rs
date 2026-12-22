//! The settings page: every setting of a task, an automation or yours as a table, the picked row, its value, and where
//! the value stands (`*` set here alone). Enter changes the picked row: a switch or a choice goes to its next value, anything else
//! is typed in the dock's box and saved with enter. Picking a row is the update's `at`; every change is its.
use super::{button, muted};
use crate::board::state::{State, Whose};
use crate::board::tags::name_say;
use crate::board::update::edit::{rows, value_say, words_of};
use crate::json::*;
use crate::store::settings_list::entry_of;
use tern_sdk::ui::{self, BadgeSpec, Column, Node, TableRow, Tone};

pub fn title(s: &State, w: &Whose) -> String {
    match w {
        Whose::Task => s.current().map(|r| format!("Settings · {}", name_say(r, &s.data.keys, 48))).unwrap_or_else(|| "Settings".into()),
        Whose::Auto => s.auto().map(|a| format!("Settings · the automation \"{}\"", crate::shown::words::clean(a.s("name")))).unwrap_or_else(|| "Settings".into()),
        Whose::You => "Settings · yours: what every task starts from".into(),
        Whose::Repo(r) => format!("Settings · your entry for {}", crate::shown::words::repo_label(r)),
    }
}
pub fn page(s: &State) -> Node<()> {
    let e = s.editing.as_ref().expect("the settings page is open");
    let all = rows(s);
    let at = e.at.min(all.len().saturating_sub(1));
    let mut t = ui::table().key("table").selectable(true).empty("Reading the settings…")
        .col(Column::new("name", "Setting").grow(2.0).priority(9.0))
        .col(Column::new("value", "Value").grow(3.0).priority(8.0))
        .col(Column::new("kind", "Changes by").priority(3.0))
        .col(Column::new("from", "").priority(5.0));
    for (i, x) in all.iter().enumerate() {
        let label = entry_of(x.s("name")).map(|en| en.label.clone()).filter(|l| !l.is_empty()).unwrap_or_else(|| x.t("name"));
        let how = match words_of(x.s("name")) { Some(w) if w.len() == 2 && w.iter().all(|v| v.is_boolean()) => "switch", Some(_) => "choice", None => "typed" };
        let mut row = TableRow::new(format!("set:{i}"))
            .cell("name", ui::span(format!("{}{}", if x.b("own") { "* " } else { "" }, label)))
            .cell("value", ui::span(value_say(x.at("value"))).style("mono"))
            .cell("kind", muted(format!("{how} · {}", x.s("name"))));
        row = row.cell("from", if x.b("own") { BadgeSpec::new("set here").tone(Tone::Accent) } else if x.s("note").is_empty() { BadgeSpec::new(x.t("from")).tone(Tone::Muted) } else { BadgeSpec::new(x.t("note")).tone(Tone::Warning) });
        if x.s("note").starts_with("does not apply") { row = row.disabled("does not apply here"); }
        t = t.row(row);
    }
    if !all.is_empty() { t = t.selected(format!("set:{at}")); }
    let picked = all.get(at);
    let line = match (picked, e.typing.is_empty()) {
        (_, false) => format!("Type the new value of {} in the box below, enter saves it, esc leaves it as it was.", e.typing),
        (Some(x), true) => match words_of(x.s("name")) { Some(w) => format!("{}: {}", x.s("name"), w.iter().map(|v| if v == x.at("value") { format!("[{}]", value_say(v)) } else { value_say(v) }).collect::<Vec<_>>().join(" · ")), None => format!("{}: type a value, then enter", x.s("name")) },
        _ => String::new(),
    };
    let head = ui::row().key("head").justify("between").align("center")
        .child(ui::text(tern_sdk::spans![ui::span(title(s, &e.whose)).style("title")]).key("title"))
        .child(ui::row().key("end").gap("sm").child(button("Put back", "k:putBack", "quiet", "ctrl+u")).child(button("Back", "back", "primary", "esc")));
    ui::col().key("page").gap("md").child(head).child(ui::text(muted(line)).key("line")).child(ui::col().key("list").grow(1.0).basis(0.0).child(t)).into()
}
