//! The filter row on top of the board: All · Needs you · Working · Ready · To do · Done · Automations · Pinned, each with
//! its count. Tab moves to the next, shift+tab back, a click picks one; the list then shows only the tasks of that
//! status. Automations are a filter as the others are: it leaves the automations' rows, in the same places and grouping;
//! Pinned leaves what is pinned, in its places and the board's grouping (pinned.rs).
use super::list::relist;
use super::Effect;
use crate::board::keys::Press;
use crate::board::state::State;
use crate::json::*;
use crate::shown::states::group_of;

/// The filters, each with the status group it shows (None: every task, the automations, what is pinned).
pub const SHOWS: [(&str, Option<&str>); 8] = [("All", None), ("Needs you", Some("needs you")), ("Working", Some("working")), ("Ready", Some("ready to approve")), ("To do", Some("to do")), ("Done", Some("done")), ("Automations", None), ("Pinned", None)];
pub const NEEDS: usize = 1;
pub const AUTOS: usize = 6;
pub const PINNED: usize = 7;

fn group(s: &State) -> Option<&'static str> { if s.archive_view { None } else { SHOWS.get(s.show).and_then(|x| x.1) } }
/// A task stays in the list of this filter: every task, those of its status, or what is pinned.
pub fn keeps_task(s: &State, r: &Obj) -> bool {
    if s.archive_view { return true; }
    if s.show == PINNED { return super::pinned::keeps(s, r); }
    s.show != AUTOS && group(s).is_none_or(|g| group_of(r) == g)
}
/// Automations stand in the list under All and under Automations.
pub fn keeps_all(s: &State) -> bool { s.show == 0 || s.show == AUTOS || s.archive_view }
/// Done shows every done task, which the other filters hide.
pub fn whole(s: &State) -> bool { group(s) == Some("done") }
/// How many each filter holds, from the tasks in view (archived ones left out), the automations' and the pinned rows
/// its filter shows.
pub fn counts(s: &State, items: &[std::sync::Arc<Obj>]) -> Vec<usize> {
    let live: Vec<&std::sync::Arc<Obj>> = items.iter().filter(|r| !r.b("archivedAt")).collect();
    SHOWS.iter().enumerate().map(|(n, (_, g))| match g { Some(g) => live.iter().filter(|r| group_of(r) == *g).count(),
        None if n == AUTOS => super::list::autos_shown(s, "").len(),
        None if n == PINNED => super::pinned::count(s, &live), None => live.len() }).collect()
}
/// Tab: the next filter; shift+tab the one before.
pub fn step(s: &mut State, p: &Press, fx: &mut Vec<Effect>) {
    let n = SHOWS.len();
    let to = if p.chord.starts_with("shift+") { (s.show + n - 1) % n } else { (s.show + 1) % n };
    set(s, to, fx);
}
/// Show the filter `n`.
pub fn set(s: &mut State, n: usize, fx: &mut Vec<Effect>) {
    s.show = n.min(SHOWS.len() - 1);
    fx.push(Effect::Save);
    relist(s);
}
/// The pinned projects' rows that stand beside the tasks under Pinned, by status (by repo, they have their own heading).
pub fn beside(s: &State) -> Vec<String> {
    if s.archive_view || s.show != PINNED || s.by_repo { return vec![]; }
    super::pinned::projects_of(s)
}
