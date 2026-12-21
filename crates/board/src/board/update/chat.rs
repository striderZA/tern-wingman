//! The chat at the bottom, from the board's side: showing and hiding the latest message, scrolling one longer than its
//! box, and what you just sent to a task's agent, which stands in the box as yours from the moment you send it until
//! its own conversation has it or it says something new.
use super::Effect;
use crate::board::state::{Sent, State};
use crate::json::*;

/// The one key for the latest message, both ways.
pub fn toggle(s: &mut State, fx: &mut Vec<Effect>) {
    s.chat_open = !s.chat_open;
    s.chat_at = None; // an opened conversation closes with it
    fx.push(Effect::Save);
}
/// Whether the box shows a message now (as the screen was last drawn): then esc hides it before it closes anything.
pub fn shown(s: &State) -> bool { s.chat_fit.is_some() }
/// A task's last words and the turn they were said in.
pub fn turn_mark(r: &Obj) -> (String, Value, Value) { let h = r.at("handled"); (r.t("said"), h.at("msg").clone(), h.at("comp").clone()) }
/// Your words to a task's agent, the moment you send them: they stand in its chat as yours at once.
pub fn note_sent(s: &mut State, id: &str, text: &str) {
    let r = s.items.iter().find(|x| x.s("id") == id).cloned().unwrap_or_default();
    s.just_sent.insert(id.into(), Sent { text: text.into(), over: turn_mark(&r), at: s.now });
}
/// What you just sent this task's agent, while it has said nothing new since.
pub fn sent_to(s: &mut State, r: &Obj) -> String {
    let Some(sent) = s.just_sent.get(r.s("id")).cloned() else { return String::new() };
    let now = turn_mark(r);
    // Still on its way: what the agent finishes meanwhile is its earlier turn, so your words stay and wait from there.
    let reads = { let kind = if r.b("agent") { r.t("agent") } else { r.t("app") }; crate::agents::kinds::kind(&kind).map(|k| k.reads_turn).unwrap_or(false) };
    let going = reads && s.pending.get(r.s("id")).map(|p| ["Tell", "far:tell"].contains(&p.kind.as_str()) && p.answered.is_none() && p.failed.is_none()).unwrap_or(false);
    if going { if let Some(x) = s.just_sent.get_mut(r.s("id")) { x.over = now; } return sent.text; }
    let moved = |a: &Value, b: &Value| !a.is_null() && !b.is_null() && a != b;
    // A program whose conversation cannot be read never says something new here: its screen shows instead.
    if now.0 != sent.over.0 || moved(&now.1, &sent.over.1) || moved(&now.2, &sent.over.2) || !reads { s.just_sent.remove(r.s("id")); return String::new(); }
    sent.text
}
/// Scroll the message `by` lines (up when negative). Down again from the end of a conversation that was opened (or
/// of a message scrolled through) closes it to the newest message alone, from its start. Nothing but what shows
/// changes: the place is yours now (view/chat_keep.rs).
pub fn scroll(s: &mut State, by: i64) -> bool {
    let (Some(f), Some(at)) = (s.chat_fit.clone(), s.chat_at.as_mut()) else { return false };
    let last = f.total.saturating_sub(f.rows);
    if by > 0 && f.top >= last && at.top.is_some() { at.top = None; return true; }
    if f.total <= f.rows { return false; }
    let top = (f.top as i64 + by).clamp(0, last as i64) as usize;
    at.top = Some(top); at.end = top >= last;
    if let Some(f) = s.chat_fit.as_mut() { f.top = top; f.above = top; f.below = last - top; }
    true
}
/// How far a key scrolls: half of what shows, so the line you were reading stays in view.
pub fn page(s: &State) -> i64 { (s.chat_fit.as_ref().map(|f| f.rows).unwrap_or(2) / 2).max(1) as i64 }
