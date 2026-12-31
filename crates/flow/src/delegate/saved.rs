//! Checking a task's saved link against Tern before trusting it. A pane Tern positively no longer lists is forgotten;
//! only the matching saved tab/pane fields are cleared, so a real replacement can be started. An unanswered Tern is
//! never treated as a missing pane: it fails visibly instead of reporting a false start.
use crate::err::Res;
use crate::json::*;
use crate::runner::Guard;
use crate::store::tasks::{update_wait, Change, Task};
use crate::tern::Tern;

pub struct Checked { pub pane: Option<Value>, pub stale: bool }
/// The pane id a task's link names, if any (the saved tab stands in when only it is left).
pub fn saved_id(t: &Obj) -> String {
    let l = t.at("link");
    if l.b("pane") { l.t("pane") } else if l.b("tab") { l.t("tab") } else { String::new() }
}
/// Ask Tern whether the saved pane is still listed. Missing: forget the board pane and say it was stale. Listed: hand
/// back the board's record when there is one. Unknown/unreachable: an error that says which.
pub fn check(api: &Tern, saved: &str) -> Res<Checked> {
    if saved.is_empty() { return Ok(Checked { pane: None, stale: false }); }
    let rec = api.pane_get(saved);
    match pane_listed(api, saved)? {
        Some(true) => Ok(Checked { pane: rec, stale: false }),
        Some(false) => { let _ = api.pane_forget(saved); Ok(Checked { pane: None, stale: true }) }
        None => crate::fail!("Could not confirm its saved terminal: Tern did not say whether pane {saved} is still open. Nothing was started; try again when Tern answers."),
    }
}
/// `None`: unknown (pending/restoring, or no answer); `Some(false)`: confirmed gone; `Some(true)`: listed.
fn pane_listed(api: &Tern, saved: &str) -> Res<Option<bool>> {
    match api.pane_listed_res(saved) {
        Ok(v) => Ok(v),
        Err(e) => crate::fail!("Could not confirm its saved terminal: Tern did not answer for pane {saved} ({}). Its daemon may be unreachable; nothing was started.", e.message),
    }
}
/// Clear only the link fields that still name the stale saved pane (never another pane, reviewer or newer link).
fn clear_in(t: &mut Obj, saved: &str) -> bool {
    if saved.is_empty() { return false; }
    let l = t.obj_mut("link");
    let mut changed = false;
    if l.s("pane") == saved { l.put("pane", Value::Null); changed = true; }
    if l.s("tab") == saved { l.put("tab", Value::Null); changed = true; }
    if changed { l.put("terminal", Value::Null); l.put("agent", Value::Null); }
    changed
}
pub fn clear(g: &mut Guard, saved: &str) -> Res<Task> {
    g.set(|t| { clear_in(t, saved); })
}
/// The same outside a runner's guard (reopening a task's space).
pub fn clear_wait(id: &str, saved: &str) -> Res<()> {
    update_wait(id, 2000, |t| Ok(if clear_in(t, saved) { Change::Write } else { Change::Keep })).map(|_| ())
}
