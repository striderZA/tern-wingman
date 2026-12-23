//! The list: one table of every row of the state's list, in its order. A heading is a row of its own (its caret says
//! open or folded; picking it folds or unfolds it), a task a row with its status dot, its words, its stage, its
//! progress, its review and pull request and its age, an automation a row of the accent's, the line that counts what
//! is hidden a quiet row that shows it. The selection is the table's. Tern scrolls and virtualizes it.
use super::{acts, tone};
use crate::board::state::{Row, State};
use crate::board::tags::{number_tag, repo_with_key};
use crate::board::update::heads;
use crate::json::*;
use crate::shown::review_words::review_tag;
use crate::shown::row_says::sentence;
use crate::shown::states::{group_of, standing};
use crate::shown::words::{age, left, pr_number};
use tern_sdk::ui::{self, BadgeSpec, Cell, Column, MeterCell, TableRow, TextAlign, TextCell, Tone};

/// The age of a row: how long it has worked, or how long ago it stopped.
fn since(ms: i64, now: i64, working: bool) -> String { if ms == 0 { String::new() } else if working { age(now - ms) } else { format!("{} ago", age(now - ms)) } }
fn muted(t: impl Into<String>) -> ui::Span { ui::span(t.into()).style("muted") }
/// What a heading reads: its caret, its name, and how many rows it holds (or hides).
fn heading(s: &State, i: usize, name: &str, machine: bool, autos: bool, shut: bool, folded: usize, folded_autos: usize, empty: bool) -> (String, String) {
    let id = match &s.rows[i] { Row::Head { id, .. } => id.as_str(), _ => "" };
    let label = if machine { name.to_string() } else if autos { "automations".to_string() }
        else if id.starts_with("head:repo\t") { repo_with_key(&heads::repo_shown(name), s.data.keys.get(name).map(|k| k.as_str()).unwrap_or("")) } else { name.to_string() };
    let held = if shut { heads::holds(folded, folded_autos) } else if empty { "0 tasks".to_string() } else {
        let n = s.rows[i + 1..].iter().take_while(|r| !matches!(r, Row::Head { .. })).filter(|r| matches!(r, Row::Rec(_) | Row::Auto(_))).count();
        if n == 0 { String::new() } else { n.to_string() }
    };
    (format!("{} {label}", if shut || empty { "▸" } else { "▾" }), held)
}

pub fn table(s: &State) -> ui::Table<()> {
    let mut t = ui::table().key("table").selectable(true)
        .empty(if crate::board::update::pinned::nothing(s) { crate::board::update::pinned::empty_says() } else if s.filter.is_empty() && s.mode != crate::board::state::Mode::Find { "No tasks yet. Type one below and press enter.".to_string() } else { format!("Nothing matches \"{}\".", s.filter) })
        .col(Column::new("n", "#").mono(true).priority(4.0))
        .col(Column::new("task", "Task").grow(2.0).priority(9.0))
        .col(Column::new("says", "Status").grow(3.0).priority(8.0))
        .col(Column::new("stage", "Stage").priority(6.5))
        .col(Column::new("done", "Progress").priority(3.0))
        .col(Column::new("rev", "R").mono(true).priority(2.0))
        .col(Column::new("pr", "PR").mono(true).priority(7.0))
        .col(Column::new("age", "Age").align(TextAlign::End).mono(true).priority(5.0));
    if !s.sel.is_empty() && s.rows.iter().any(|r| row_id(r, 0) == s.sel) { t = t.selected(s.sel.clone()); }
    for (i, r) in s.rows.iter().enumerate() {
        match r {
            Row::Head { name, autos, id, machine, folded, folded_autos, empty } => {
                let (lead, held) = heading(s, i, name, *machine, *autos, r.shut(), *folded, *folded_autos, *empty);
                let group = if *machine { "" } else { name.as_str() };
                let tn = if *autos { Tone::Accent } else { tone::of_group(group) };
                t = t.row(TableRow::new(id.clone())
                    .cell("task", TextCell::new(tern_sdk::spans![ui::span(lead).style("strong"), if held.is_empty() { ui::span("") } else { muted(format!("  {held}")) }]).tone(tn))
                    .title(if r.shut() { "Enter or a click unfolds it" } else { "Enter or a click folds it" }));
            }
            Row::Rec(o) => {
                let tone = tone::of(o);
                let pr = if o.b("pr") { pr_number(o) } else { String::new() };
                let prog: Cell = if o.at("progress").is_number() && o.s("state") != "done" {
                    let mut m = MeterCell { value: Some((o.f("progress") / 100.0).clamp(0.0, 1.0)), tone: Some(tone.clone()), ..Default::default() };
                    if o.at("eta").is_number() { m.title = Some(format!("{}% · {} left", o.i("progress"), left(o.i("eta")))); }
                    Cell::Meter(m)
                } else { Cell::from(String::new()) };
                let title = if o.b("title") { crate::shown::words::clean(o.s("title")) } else { "(no title)".to_string() };
                let group = group_of(o);
                let attention = group == "needs you" || group == "ready to approve";
                let pin = if o.b("pinned") { " ★" } else { "" };
                let mark = if s.sel == o.t("id") { "› " } else { "" };
                let name: ui::Text = if attention || !mark.is_empty() { tern_sdk::spans![ui::span(format!("{mark}{title}{pin}")).style(if attention { "strong" } else { "accent" })].into() } else { format!("{title}{pin}").into() };
                // What to press, first, on a row that waits for you; what the row says after it.
                let says: Cell = match acts::acts(s, o).first().filter(|a| a.variant == "primary" && attention) {
                    Some(a) => TextCell::new(tern_sdk::spans![ui::span(format!("{} {}", a.label, a.key())).style("accent"), muted(match sentence(o).text() { t if t.is_empty() => t, t => format!(" · {t}") })]).into(),
                    None => muted(sentence(o).text()).into(),
                };
                let mut row = TableRow::new(o.t("id"))
                    .cell("n", number_tag(o, &s.data.keys))
                    .cell("task", TextCell::new(name).dot(tone.clone()).title(tone::mark(o)))
                    .cell("says", says)
                    .cell("stage", BadgeSpec::new(standing(o)).tone(tone.clone()).title(tone::mark(o)))
                    .cell("done", prog)
                    .cell("rev", review_tag(o))
                    .cell("pr", pr)
                    .cell("age", since(o.i("at"), s.now, o.s("state") == "working"));
                if let Some(p) = s.pending.get(&o.t("id")).filter(|p| !p.word.is_empty()) { row = row.cell("says", ui::span(p.word.clone()).style("muted")); }
                for m in acts::menu_of(s, o) { row = row.menu(m); }
                t = t.row(row);
            }
            Row::Note(text) => {
                t = t.row(TableRow::new(row_id(r, i)).cell("task", muted(text.clone())).title("Click to show them"));
            }
            Row::Auto(a) => {
                let w = a.at("rowNow");
                t = t.row(TableRow::new(a.t("row"))
                    .cell("n", if a.b("on") { "on" } else { "off" })
                    .cell("task", TextCell::new(crate::shown::words::clean(a.s("name"))).icon("clock").tone(if a.b("on") { Tone::Accent } else { Tone::Muted }))
                    .cell("says", muted(format!("{} · {}", w.s("trigger"), w.s("when"))))
                    .cell("stage", BadgeSpec::new("automation").tone(if a.b("on") { Tone::Accent } else { Tone::Muted }))
                    .cell("age", w.t("age"))
                    .menu(if a.b("on") { "Turn off" } else { "Turn on" }).menu("Fire now").menu("Whole automation").menu("Remove"));
            }
        }
    }
    t
}
/// The id of a row of the list as the table has it: a heading's, a task's, an automation's, or `note:<n>`.
pub fn row_id(r: &Row, i: usize) -> String {
    match r { Row::Head { id, .. } => id.clone(), Row::Rec(o) => o.t("id"), Row::Auto(a) => a.t("row"), Row::Note(_) => format!("note:{i}") }
}
