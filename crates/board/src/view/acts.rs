//! What can be done to the selected task right now, as the buttons of its card, its row's menu and the first lines of the
//! `?` menu say it: a label, the key it stands for, and how it looks. Every one is a key of the board's (keys.rs): a click does what
//! the key does, so the business logic is the update's alone. The conditions are those of the hint line of v1.0.0.
use crate::board::keys::{chord, name, K};
use crate::board::state::State;
use crate::board::update::actions::{attempt_now, choosing, has_agent, running};
use crate::json::*;
use crate::shown::states::{can_send_error, failed_review, failure_for, in_review, is_agent, stuck_finishing};

#[derive(Clone, Debug, PartialEq)]
pub struct Act { pub label: String, pub k: K, pub variant: &'static str }
impl Act {
    fn new(label: impl Into<String>, k: K) -> Act { Act { label: label.into(), k, variant: "quiet" } }
    fn primary(mut self) -> Act { self.variant = "primary"; self }
    fn danger(mut self) -> Act { self.variant = "danger"; self }
    /// The chord that does it, to print on its button.
    pub fn key(&self) -> String { let c = chord(self.k); if c.is_empty() { name(self.k) } else { c } }
    /// The press of its key.
    pub fn press(&self) -> crate::board::keys::Press { super::input::press_k(self.k) }
}
/// The actions on a task, the main one first.
pub fn acts(s: &State, r: &Obj) -> Vec<Act> {
    let st = |x: &str| r.s("stage") == x;
    let agent_on = is_agent(r);
    let sendable = crate::store::reviews::current_review(r).map(crate::gate::sendable).unwrap_or(false);
    let failure = failure_for(r);
    let mut v: Vec<Act> = vec![];
    let mut push = |a: Act| if !v.iter().any(|x| x.k == a.k) { v.push(a) };
    if r.b("archivedAt") {
        push(Act::new("Restore", K::Archive).primary());
        push(Act::new("Remove", K::Stop).danger());
        return v;
    }
    if choosing(s, r) {
        if let Some(c) = attempt_now(s, r) {
            if st("pick") { push(Act::new(format!("Keep attempt {}", c.s("letter")), K::Yes).primary()); }
            push(Act::new("Next attempt", K::NextAttempt));
            push(Act::new(format!("Open attempt {}", c.s("letter")), K::Open));
        }
    } else if in_review(r) {
        push(Act::new("Approve", K::Yes).primary());
        if sendable { push(Act::new("Send the review back", K::SendBack)); }
    } else if failed_review(r) {
        if sendable { push(Act::new("Send the review back", K::SendBack).primary()); }
        push(Act::new("Merge anyway", K::Yes));
    } else if st("approval") && r.b("syncBlocked") {
    } else if st("approval") && r.s("state") == "blocked" {
        if failure.as_ref().map(|f| f.b("agentCanFix") && !f.b("sentAt")).unwrap_or(false) { push(Act::new("Send it to the agent to fix", K::SendBack).primary()); }
        push(Act::new("Retry the merge", K::Yes));
    } else if st("stopped") && r.b("limitStop") {
        push(Act::new("Carry on", K::SendBack).primary());
        if r.at("limitStop").s("role") != "reviewer" { push(Act::new("Use its work as it is", K::Yes)); }
    } else if st("nosummary") {
        push(Act::new("Tell it to continue", K::SendBack).primary());
        push(Act::new("Use its work as it is", K::Yes));
    } else if failure.as_ref().map(|f| f.b("agentCanFix")).unwrap_or(false) {
        if !(failure.as_ref().unwrap().b("sentAt") && r.s("state") == "working") { push(Act::new("Send it to the agent to fix", K::SendBack).primary()); }
        if st("failed") { push(Act::new("Retry as it is", K::Yes)); }
    } else if failure.is_some() {
        if st("failed") || r.s("kind") == "auth" { push(Act::new("Retry", K::Yes).primary()); }
    } else if r.s("state") == "error" && can_send_error(r) {
        push(Act::new("Send it to the agent to fix", K::SendBack).primary());
        if st("failed") { push(Act::new("Retry as it is", K::Yes)); }
    } else if st("plan") && r.s("state") == "blocked" {
        push(Act::new("Approve the plan", K::Yes).primary());
    } else if agent_on && r.s("state") == "blocked" && r.s("kind") == "question" {
        // Space is a typed character: with words in the box, or already talking to the agent, it would be typed, not press the key.
        if s.value().is_empty() && !s.reply { push(Act::new("Answer it", K::Talk).primary()); }
    } else if agent_on && r.s("state") == "blocked" && r.s("kind") == "permission" {
        push(Act::new("Say yes to its agent", K::Yes).primary());
    } else if stuck_finishing(r) {
        push(Act::new("Finish with what it said last", K::Yes).primary());
    } else if let Some((what, _)) = crate::board::update::link::of(r).filter(|_| st("done")) {
        push(Act::new(format!("Open its {what}"), K::OpenLink).primary());
    }
    if has_agent(r) && r.at("link").b("pane") { push(Act::new("Open agent", K::Open)); }
    if !agent_on && ["todo", "progress"].contains(&r.s("stage")) || (r.s("state") == "working" && r.s("stage") == "progress") { push(Act::new("Put an agent on it", K::Delegate).primary()); }
    if !agent_on && r.s("state") != "done" && !["todo", "progress"].contains(&r.s("stage")) && r.s("stage") == crate::after::STAGE { push(Act::new("Start now", K::Delegate)); }
    if r.s("state") == "working" && agent_on || (agent_on && r.s("state") == "blocked") { push(Act::new("Stop", K::Stop).danger()); }
    else if !agent_on { push(Act::new(if r.s("stage") == "progress" { "Put back in to do" } else { "Remove" }, K::Stop).danger()); }
    else { push(Act::new("Remove", K::Stop).danger()); }
    push(Act::new(if r.b("pinned") { "Unpin" } else { "Pin" }, K::Pin));
    push(Act::new("Archive", K::Archive));
    v
}
/// The label an action goes by in the row's menu: Queue it for a task waiting to start, Cancel it for a task whose
/// agent or queue place is running, and its own label otherwise.
fn menu_label(r: &Obj, a: &Act) -> String {
    match a.k {
        K::Delegate if a.label == "Put an agent on it" => "Queue it".to_string(),
        K::Stop if running(r) && !r.b("archivedAt") && a.label != "Put back in to do" => "Cancel it".to_string(),
        _ => a.label.clone(),
    }
}
/// The row's menu: every action by its label.
pub fn menu_of(s: &State, r: &Obj) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for a in acts(s, r) {
        let label = menu_label(r, &a);
        if !v.contains(&label) { v.push(label); }
    }
    v.push("Whole task".into());
    v.push("Settings".into());
    v
}
/// The key a label of a row's menu stands for. A label the row no longer offers (the task changed while its menu was
/// open) has no key, so a stale click does nothing.
pub fn press_of(s: &State, r: &Obj, label: &str) -> Option<crate::board::keys::Press> {
    match label {
        "Whole task" => Some(crate::board::keys::Press::chord(&chord(K::Panel))),
        "Settings" => Some(crate::board::keys::Press::chord(&chord(K::Settings))),
        l => acts(s, r).into_iter().find(|a| menu_label(r, a) == l).map(|a| a.press()),
    }
}
