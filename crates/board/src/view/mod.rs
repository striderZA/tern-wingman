//! The native view of the board: Tern's declarative nodes (`tern_sdk::ui`) built from the board's state, and their wire
//! form (`{main, dock, layer}` as JSON) sent to the plugin's board block, which hands it to Tern to draw. Nothing here
//! draws or lays out: the table, the detail card, the stats strip and the dock editor are kinds Tern knows. The
//! actions a button or a row menu sends are named here (`delegate`, `approve`, `stop`, `yes`, `no`) and read back
//! by `input.rs`.
mod detail;
pub mod input;
use crate::board::state::{Row, State};
use crate::json::*;
use crate::shown::states::{group_of, standing};
use tern_sdk::ui::{self, Actions, BadgeSpec, Column, Node, StatItem, TableRow, TextAlign, TextCell, Tone, View};

pub fn tone_of(r: &Obj) -> Tone {
    match group_of(r) { "needs you" => Tone::Error, "ready to approve" => Tone::Success, "working" => Tone::Accent, "done" => Tone::Neutral, _ => Tone::Pending }
}
/// A button that sends its action by name.
pub(crate) fn button(label: &str, act: &str, variant: &str, key: &str) -> ui::Button<()> {
    let b = ui::button(label).key(act).variant(variant).actions(Actions::new().click(act));
    if key.is_empty() { b } else { b.keys([key]) }
}
fn muted(t: impl Into<String>) -> ui::Span { ui::span(t.into()).style("muted") }
/// How long ago, short: `4m`, `2h`, `3d`.
fn age(ms: i64, now: i64) -> String {
    let s = ((now - ms) / 1000).max(0);
    match s { 0..60 => format!("{s}s"), 60..3600 => format!("{}m", s / 60), 3600..86400 => format!("{}h", s / 3600), _ => format!("{}d", s / 86400) }
}
fn tasks<'a>(s: &'a State) -> Vec<&'a Obj> { s.rows.iter().filter_map(|r| if let Row::Rec(o) = r { Some(&**o as &Obj) } else { None }).collect() }

fn head(s: &State, rows: &[&Obj]) -> Node<()> {
    let n = |g: &str| rows.iter().filter(|r| group_of(r) == g).count();
    let meta = format!("{} working · {} waiting for you", n("working"), n("needs you") + n("ready to approve"));
    ui::row().key("head").justify("between").align("center")
        .child(ui::text(tern_sdk::spans![ui::span("Wingman").style("title"), " ", muted(meta)]).key("title"))
        .child(ui::row().key("end").gap("sm").align("center").child(button("Delegate", "delegate", "primary", "ctrl+s"))).into()
}
fn stats(rows: &[&Obj]) -> Node<()> {
    let n = |g: &str| rows.iter().filter(|r| group_of(r) == g).count();
    let mut waiting = StatItem::new("Waiting", (n("needs you") + n("ready to approve")).to_string()).sub("for you");
    if n("needs you") + n("ready to approve") > 0 { waiting = waiting.tone(Tone::Pending); }
    ui::stats([StatItem::new("Working", n("working").to_string()), waiting, StatItem::new("To do", n("to do").to_string()), StatItem::new("Done", n("done").to_string())]).key("stats").into()
}
fn table(s: &State, rows: &[&Obj]) -> ui::Table<()> {
    let mut t = ui::table().key("table").selectable(true).empty("No tasks yet. Type one below and press enter.")
        .col(Column::new("n", "#").mono(true).priority(2.0))
        .col(Column::new("task", "Task").grow(1.0).priority(6.0))
        .col(Column::new("stage", "Stage").priority(5.0))
        .col(Column::new("age", "Age").align(TextAlign::End).mono(true).priority(3.0));
    if !s.sel.is_empty() && rows.iter().any(|r| r.s("id") == s.sel) { t = t.selected(s.sel.clone()); }
    for r in rows {
        let tone = tone_of(r);
        t = t.row(TableRow::new(r.t("id"))
            .cell("n", r.t("n"))
            .cell("task", TextCell::new(r.t("title")).dot(tone.clone()))
            .cell("stage", BadgeSpec::new(standing(r)).tone(tone))
            .cell("age", age(r.i("at"), s.now))
            .menu("delegate").menu("stop"));
    }
    t
}
/// The dock: the question that waits for a yes, the draft, and the line of keys.
fn dock(s: &State) -> Node<()> {
    let mut parts: Vec<Node<()>> = vec![];
    if let Some(a) = &s.ask {
        let buttons = ui::row().gap("sm").child(button("No", "no", "quiet", "n")).child(button("Yes", "yes", if a.danger { "danger" } else { "primary" }, "y"));
        let mut c = ui::card().key("ask").tone(if a.danger { Tone::Error } else { Tone::Pending }).head(a.q.clone()).end(buttons);
        if !a.detail.is_empty() { c = c.child(ui::text(a.detail.clone()).key("detail")); }
        parts.push(c.into());
    }
    let draft = s.value();
    parts.push(ui::editor().key("draft").text(draft).placeholder("New task… (enter adds it, ctrl+s adds it and delegates)").readonly(true).into());
    let key = |k: &str| ui::span(k).style("key");
    let note: String = if s.msg.is_empty() { String::new() } else { s.msg.clone() };
    parts.push(ui::row().key("legend").justify("between").align("center")
        .child(ui::text(tern_sdk::spans![key("↑"), key("↓"), muted(" move  "), key("enter"), muted(" add  "), key("ctrl+s"), muted(" delegate  "), key("ctrl+l"), muted(" approve  "), key("ctrl+x"), muted(" stop")]).key("keys"))
        .child(ui::text(muted(note)).key("note")).into());
    ui::col().key("dock").gap("sm").children(parts).into()
}
/// The whole board, in the wire form of a view: `{main, dock}`.
pub fn view(s: &State) -> Value {
    let rows = tasks(s);
    let mut list: Vec<Node<()>> = vec![ui::col().key("list").gap("sm").grow(1.0).basis(0.0).children(vec![Node::from(table(s, &rows))]).into()];
    if let Some(r) = s.current() { list.push(detail::card(r, s.now)); }
    let body = ui::row().key("body").align("stretch").gap("lg").children(list);
    let main: Node<()> = ui::col().key("page").gap("md").children(vec![head(s, &rows), stats(&rows), body.into()]).into();
    let v: View<()> = View::new().main(main).dock(dock(s));
    let regions = v.regions();
    let names = ["main", "dock", "layer"];
    Value::Object(regions.iter().zip(names).filter_map(|(n, name)| n.map(|n| (name.to_string(), n.to_json()))).collect())
}
/// The title of the block and what Tern's inbox is told of it.
pub fn summary(s: &State) -> (String, Value) {
    let rows = tasks(s);
    let n = |g: &str| rows.iter().filter(|r| group_of(r) == g).count();
    let waiting = n("needs you") + n("ready to approve");
    let title = if waiting > 0 { format!("Wingman ({waiting})") } else { "Wingman".to_string() };
    let status = if waiting > 0 { json!({ "state": "blocked", "kind": "question", "msg": format!("{waiting} waiting for you") }) } else if n("working") > 0 { json!({ "state": "working", "msg": format!("{} working", n("working")) }) } else { Value::Null };
    (title, status)
}
