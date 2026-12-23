//! The top of the board: its title and what waits for you, the buttons that always apply, the stats strip and the row of
//! tabs, which are the filters of the list (All, Needs you, Working, Ready, To do, Done, Automations, Pinned), each with its count.
use super::{button, muted, tone};
use crate::board::keys::{chord, K};
use crate::board::state::State;
use crate::board::update::shows::SHOWS;
use crate::json::*;
use crate::shown::states::group_of;
use tern_sdk::ui::{self, Node, StatItem};

/// The tasks in view, archived ones left out, whatever the filter shown.
fn live(s: &State) -> Vec<&Obj> { s.data.items.iter().filter(|r| !r.b("archivedAt")).map(|r| &**r).collect() }
fn n_of(rows: &[&Obj], g: &str) -> usize { rows.iter().filter(|r| group_of(r) == g).count() }
pub fn head(s: &State) -> Node<()> {
    let rows = live(s);
    let waiting = n_of(&rows, "needs you") + n_of(&rows, "ready to approve");
    let meta = if s.archive_view { format!("archive · {} archived", s.data.items.iter().filter(|r| r.b("archivedAt")).count()) }
        else { let repo = if s.data.repo.is_empty() { String::new() } else { format!("{} · ", crate::shown::words::repo_label(&s.data.repo)) }; format!("{repo}{} working · {waiting} waiting for you", n_of(&rows, "working")) };
    let mut end = ui::row().key("end").gap("sm").align("center").wrap(true);
    if s.archive_view { end = end.child(button("Back to the board", "k:archiveView", "quiet", &chord(K::ArchiveView))); }
    else {
        end = end.child(button("Archive", "k:archiveView", "quiet", &chord(K::ArchiveView)))
            .child(button(if s.by_repo { "By status" } else { "By repo" }, "k:byRepo", "quiet", &chord(K::ByRepo)))
            .child(button(if s.all_done { "Hide done" } else { "All done" }, "k:allDone", "quiet", &chord(K::AllDone)));
    }
    end = end.child(button("Keys", "k:menu", "quiet", ""));
    if !s.archive_view { end = end.child(button("Delegate", "k:delegate", "primary", &chord(K::Delegate))); }
    ui::row().key("head").justify("between").align("center").gap("sm").wrap(true)
        .child(ui::text(tern_sdk::spans![ui::span("Wingman").style("title"), "  ", muted(meta)]).key("title"))
        .child(end).into()
}
pub fn stats(s: &State) -> Node<()> {
    let rows = live(s);
    let waiting = n_of(&rows, "needs you") + n_of(&rows, "ready to approve");
    let mut needs = StatItem::new("Needs you", n_of(&rows, "needs you").to_string());
    if n_of(&rows, "needs you") > 0 { needs = needs.tone(tone::of_group("needs you")); }
    let mut ready = StatItem::new("Ready", n_of(&rows, "ready to approve").to_string());
    if n_of(&rows, "ready to approve") > 0 { ready = ready.tone(tone::of_group("ready to approve")); }
    let mut work = StatItem::new("Working", n_of(&rows, "working").to_string());
    if n_of(&rows, "working") > 0 { work = work.tone(tone::of_group("working")); }
    let _ = waiting;
    ui::stats([needs, ready, work, StatItem::new("To do", n_of(&rows, "to do").to_string())]).key("stats").into()
}
/// The filters as tabs. Not in the archive, which is a list of its own.
pub fn tabs(s: &State) -> Option<Node<()>> {
    if s.archive_view { return None; }
    let mut t = ui::tabs().key("tabs").active(format!("show:{}", s.show));
    for (n, (name, _)) in SHOWS.iter().enumerate() {
        let count = s.show_n.get(n).copied().unwrap_or(0);
        t = t.tab(format!("show:{n}"), format!("{name} {count}"));
    }
    Some(t.into())
}
/// The find or filter line: what it is and how to clear it.
pub fn find(s: &State) -> Option<Node<()>> {
    let f = crate::board::update::list::filter_now(s);
    if f.is_empty() { return None; }
    let n = s.rows.iter().filter(|r| matches!(r, crate::board::state::Row::Rec(_))).count();
    Some(ui::row().key("find").gap("sm").align("center")
        .child(ui::text(tern_sdk::spans![ui::span(format!("filter \"{f}\"")).style("accent"), muted(format!(" · {n} found"))]).key("said"))
        .child(button("Clear", "back", "quiet", "esc")).into())
}
