//! The dock: the text box as Tern's editor (its text, caret and picture chips are the board's, kept by the text box), what
//! the box is for, the line of keys for this moment, and the board's own message.
use super::{acts, muted};
use crate::board::keys::{name, pair, K};
use crate::board::state::{Mode, State};
use crate::board::tags::number_tag;
use crate::shown::ink::Ink;
use tern_sdk::ui::{self, Decor, Node};

/// What the box says while it is empty: who gets the words.
fn placeholder(s: &State) -> String {
    if let Some(e) = &s.editing { if !e.typing.is_empty() { return format!("New value for {} (enter saves, esc leaves it)", e.typing); } return "Pick a row, then enter to change it".into(); }
    if s.mode == Mode::Find { return "Find: type to show only the tasks that match".into(); }
    if s.reply { if let Some(r) = s.current() { return format!("Message to {}'s agent… (enter sends)", number_tag(r, &s.data.keys)); } }
    if s.data.ready { return format!("Ask the {}… (enter sends it, {} sends it and starts what it adds)", crate::board::update::actions::asked(s).map(|c| c.name.clone()).unwrap_or_else(|| "Coordinator".into()), name(K::Delegate)); }
    "New task… (enter adds it, ctrl+s adds it and puts an agent on it)".into()
}
pub fn editor(s: &State) -> ui::Editor<()> {
    let raw = s.input.raw();
    let mut e = ui::editor().key("draft").text(raw).cursor(s.input.caret16()).placeholder(placeholder(s)).max_lines(8_u32);
    let chips: Vec<Decor> = s.input.chips16().into_iter().map(|(from, to)| Decor { from, to, s: "accent strong".into(), fx: None }).collect();
    if !chips.is_empty() { e = e.decor(chips); }
    e
}
fn key(k: &str) -> ui::Span { ui::span(k).style("key") }
/// The keys of this moment, the main one first.
pub fn hints(s: &State) -> Vec<(String, String)> {
    let p = |k: &str, w: &str| (k.to_string(), w.to_string());
    if s.ask.is_some() { return vec![p("y", "yes"), p("n", "no")]; }
    if s.menu.is_some() { return vec![p("↑ ↓", "pick a key"), p(&name(K::Enter), "press it"), p(&name(K::Back), "close the menu")]; }
    if let Some(e) = &s.editing {
        return if !e.typing.is_empty() { vec![p(&name(K::Enter), "save this value"), p(&name(K::Back), "leave it as it is")] }
        else { vec![p(&pair(K::Up), "move"), p(&name(K::Enter), "change"), p(&name(K::PutBack), "put back"), p(&name(K::Back), "back")] };
    }
    if s.mode == Mode::Find { return vec![p(&name(K::Enter), "keep the filter"), p(&name(K::Back), "cancel")]; }
    if !s.value().is_empty() {
        let mut v = vec![p(&name(K::Enter), if s.reply { "send to the agent" } else if s.data.ready { "send to the coordinator" } else { "add it as a task" })];
        if !s.reply { v.push(p(&name(K::Delegate), if s.data.ready { "send it and start what it adds" } else { "add it and put an agent on it" })); }
        v.push(p("shift+enter", "new line"));
        v.push(p(&name(K::Back), "put away"));
        return v;
    }
    let mut v: Vec<(String, String)> = vec![];
    if let Some(r) = s.current() { for a in acts::acts(s, r).into_iter().take(3) { v.push((a.key(), a.label.to_lowercase())); } }
    v.push(p(&name(K::Menu), "all keys"));
    v
}
pub fn legend(s: &State) -> Node<()> {
    let mut spans: Vec<ui::Span> = vec![];
    for (k, w) in hints(s) { spans.push(key(&k)); spans.push(muted(format!(" {w}   "))); }
    let note = if let Some((_, by_esc)) = s.closing { let k = name(K::Close); if by_esc { format!("{k} closes the board") } else { format!("Press {k} again to close the board") } } else { s.msg.clone() };
    let style = match s.msg_kind { Ink::Red if s.closing.is_none() => "error", Ink::Yellow if s.closing.is_none() => "warning", _ => "muted" };
    ui::row().key("legend").justify("between").align("center").gap("md")
        .child(ui::text(spans).key("keys"))
        .child(ui::text(ui::span(note).style(style)).key("note")).into()
}
/// The chat with the coordinator the box talks to: who it is and how it stands, and its latest message (yours, while it has
/// not answered). Hidden with the chat key, and while the box talks to a task's agent.
fn chat(s: &State) -> Option<Node<()>> {
    if !s.chat_open || s.reply || !s.data.ready { return None; }
    let line = crate::board::update::actions::asked(s)?;
    let stands = crate::status_words::coordinator_stands(&line.state, &line.error);
    let (who, ink) = if !line.error.is_empty() { (line.error.clone(), "error") } else if !line.sent.is_empty() { (format!("You: {}", line.sent), "muted") } else if !line.asks.is_empty() { (line.asks.clone(), "warning") } else { (line.said.clone(), "") };
    let head = ui::text(vec![ui::span(line.name.clone()).style("strong"), muted(format!(" · {stands}  ({} goes into it, {} hides this)", name(K::Open), name(K::ChatMessage)))]).key("chat-head");
    let mut c = ui::col().key("chat").gap("xs").child(head);
    if !who.trim().is_empty() {
        let cut = if who.chars().count() > 1200 { format!("{}…", who.chars().take(1200).collect::<String>()) } else { who };
        let said: Node<()> = if ink.is_empty() { ui::md(cut).key("chat-said").into() } else { ui::text(ui::span(cut).style(ink)).key("chat-said").into() };
        c = c.child(said);
    }
    Some(c.into())
}
pub fn dock(s: &State) -> Node<()> {
    let mut d = ui::col().key("dock").gap("sm");
    if let Some(c) = chat(s) { d = d.child(c); }
    d.child(editor(s))
        .child(legend(s))
        .into()
}
