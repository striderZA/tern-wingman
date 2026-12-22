//! Tern's tones in place of the board's own colours: each meaning the board had one colour for keeps one tone. Amber is
//! the agent working (`warning`), blue the reviewer (`info`), green ready for you (`success`), red it needs you or it
//! failed (`error`), magenta waiting for a free slot (`pending`), grey to do and done (`muted`), the accent the
//! automations and the board's own marks. The theme is Tern's: nothing here names a colour.
use crate::json::*;
use crate::shown::ink::Ink;
use crate::shown::states::{group_of, status_ink};
use tern_sdk::ui::Tone;

pub fn of_ink(i: Ink) -> Tone {
    match i {
        Ink::Red => Tone::Error,
        Ink::Green => Tone::Success,
        Ink::Yellow | Ink::Peach => Tone::Warning,
        Ink::Review => Tone::Info,
        Ink::Queue => Tone::Pending,
        Ink::Accent | Ink::Teal | Ink::Mauve | Ink::Auto => Tone::Accent,
        Ink::Check | Ink::Text | Ink::Plain | Ink::Soft => Tone::Neutral,
        Ink::Muted | Ink::Todo | Ink::Rule | Ink::Dim | Ink::Sidebar | Ink::Selection => Tone::Muted,
    }
}
/// The tone of a task: its mark's colour.
pub fn of(r: &Obj) -> Tone { of_ink(status_ink(r)) }
/// The tone of a status group's heading.
pub fn of_group(g: &str) -> Tone {
    match g { "needs you" => Tone::Error, "ready to approve" => Tone::Success, "working" => Tone::Warning, "done" => Tone::Muted, "automations" => Tone::Accent, _ => Tone::Muted }
}
/// The mark a row carries besides its colour, so no two states are told apart by colour alone.
pub fn mark(r: &Obj) -> &'static str {
    use crate::shown::states::{board_step, under_review};
    if r.b("archivedAt") { return "▣"; }
    if under_review(r) { return "◑"; }
    if board_step(r) { return "◇"; }
    if crate::shown::queue::queued(r) { return "◷"; }
    match group_of(r) {
        "needs you" => match r.s("kind") { "question" => "?", "auth" => "@", "permission" => "!", _ if r.s("state") == "error" => "✗", _ => "!" },
        "ready to approve" => "◆",
        "working" => "◐",
        "done" => "✓",
        _ => "○",
    }
}
