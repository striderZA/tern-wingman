//! The detail card of the selected task: what it is, where its work is, what it last said, and the one primary action.
use super::{button, tone_of};
use crate::json::*;
use crate::shown::states::{in_review, is_live, standing};
use tern_sdk::ui::{self, Node};

pub fn card(r: &Obj, _now: i64) -> Node<()> {
    let mut c = ui::card().key("detail").tone(tone_of(r)).head(r.t("title")).meta(standing(r));
    // The one primary action of the card: the yes that merges finished work, or the start of an agent.
    if in_review(r) { c = c.end(button("Approve", "approve", "primary", "ctrl+l")); }
    else if r.s("stage") == "todo" { c = c.end(button("Delegate", "delegate", "primary", "ctrl+s")); }
    let mut kv = ui::kv();
    for (label, key) in [("Task", "id"), ("Stage", "stage"), ("Branch", "branch"), ("Worktree", "worktree")] {
        if !r.t(key).is_empty() { kv = kv.item(label, ui::span(r.t(key)).style("mono")); }
    }
    c = c.child(kv.key("kv"));
    let said = r.t("said");
    if !said.is_empty() { c = c.child(ui::md(said).key("said")); }
    if is_live(r) { c = c.child(ui::row().key("bar").gap("sm").child(button("Stop", "stop", "danger", "ctrl+x"))); }
    c.min(ui::Bound::w(ui::Extent::Ch(44.0))).max(ui::Bound::w(ui::Extent::Ch(56.0))).into()
}
