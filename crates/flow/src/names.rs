//! The names the board gives a task's tabs and spaces on Tern: plain text, the same words the flow matches on.
use crate::json::*;

pub const AGENT_TAB: &str = "Agent";
pub const PLAN_REVIEW_TAB: &str = "Plan review";
/// The tab of the reviewer that compares a task's attempts.
pub const PICKER_TAB: &str = "Picker";
/// The number is the review round: the one in the row's `R#2`.
pub fn reviewer_tab(round: i64, by: &str) -> String { format!("Reviewer #{round}{}", if by.is_empty() { String::new() } else { format!(" ({by})") }) }
/// The tab of a task's agent: its letter for an attempt, and the agent it runs.
pub fn agent_tab(t: Option<&Obj>) -> String {
    let Some(t) = t else { return AGENT_TAB.into() };
    let letter = if t.b("letter") { t.t("letter") } else { t.at("picked").t("letter") };
    format!("{AGENT_TAB}{}{}", if letter.is_empty() { String::new() } else { format!(" {letter}") }, if t.b("on") { format!(" ({})", t.s("agent")) } else { String::new() })
}
/// The label of a task's session: its id and its title.
pub fn space_label(t: &Obj) -> String { [t.s("id"), t.s("title")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ") }
