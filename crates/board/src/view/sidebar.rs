//! The repo sidebar's data: the board's live tasks as repo → task → worker and reviewer, each agent's pane by its Tern pane
//! number once its tab is open. Each task carries its Wingman status, and each agent Tern's live state of its omp, kept
//! apart: the two are different facts and the sidebar shows both. It is read from the tasks the board already has, and sent
//! to the plugin's window half, which lists it in Tern's sidebar and focuses a pane when it is clicked. Nothing here creates,
//! moves, renames or closes a session, a tab or a worktree, and nothing here changes a task.
use crate::json::*;
use crate::shown::states::{failed_review, failure_for, in_review, needs_you, reviewing, standing, who_stands};
use crate::shown::queue::queued;
use std::collections::BTreeMap;

/// What the board knows of one agent's pane: its Tern pane number once its tab is open, and Tern's live state of its omp
/// when that is known fresh (serve decides that: `omp` is None for a pane that is not open or a state that is not heard).
pub struct Live { pub pane: Option<String>, pub omp: Option<&'static str> }

/// Tern's agent state in the sidebar's words: omp working, waiting for input, or idle. Any other state is not shown: the
/// sidebar does not guess one.
pub fn omp_word(state: &str) -> Option<&'static str> {
    match state { "working" => Some("working"), "waiting_input" => Some("waiting"), "idle" => Some("idle"), _ => None }
}

/// A task's Wingman status: a key (the row's style), the words that say it, and how much it needs you (`rank`, 0 for none,
/// higher first). A failure or a failed review needs you most; then what waits for your yes or your answer.
pub fn wingman(r: &Obj) -> (&'static str, String, u8) {
    if failed_review(r) { return ("failed-review", "failed review".into(), 4); }
    if in_review(r) { return ("ready", "ready for review".into(), 3); }
    if reviewing(r) && r.s("state") == "working" { return ("review", format!("review round {}", tw_core::store::reviews::review_round(r).max(1)), 0); }
    // A merge that failed, a branch behind main, or an error: the board's own words for it, never "needs approval".
    let (_, said) = who_stands(r);
    if said == tw_core::status_words::words::WRONG { return ("wrong", said, 4); }
    if said == tw_core::status_words::words::BEHIND { return ("behind", said, 3); }
    if r.s("state") == "working" && !queued(r) { return ("working", "working".into(), 0); }
    // A permission the board asks for in a step of its own (pushing, merging): not a reviewer's or the plan's, nor a failure.
    let plain_ask = r.s("state") == "blocked" && r.s("kind") == "permission" && !reviewing(r) && !["plan", "pick"].contains(&r.s("stage")) && failure_for(r).is_none();
    if plain_ask { return ("approval", "needs approval".into(), 3); }
    ("other", standing(r), if needs_you(r) { 3 } else { 0 })
}

/// One agent of a task: the board's own pane id (`tp…`), its Tern pane number (null until it is open) and its live omp state.
/// `open` collects the agent's pane and whether its omp waits on you, for the task's focus and attention.
fn agent(task: &mut Value, name: &str, stable: &str, live: &impl Fn(&str) -> Live, open: &mut Vec<(bool, String)>) {
    if stable.is_empty() { return; }
    let l = live(stable);
    if let Some(p) = &l.pane { open.push((l.omp == Some("waiting"), p.clone())); }
    task[name] = json!({ "stable": stable, "pane": l.pane, "omp": l.omp });
}

/// The projection: the repos in name order, each with its live tasks in the board's order. `live` maps a board pane id to
/// its Tern pane and live state. An archived task is left out, a task with no repo is kept under "".
/// A task carries `attention`: twice its Wingman rank, plus one when an open agent of it waits on you, so the Wingman state
/// decides the order and the native state only breaks a tie (0 when nothing needs you). `focus` is the Tern pane a jump to
/// the task focuses: the agent that waits on you first, else the first one open (null when none is open).
pub fn projection<'a>(items: impl IntoIterator<Item = &'a Obj>, live: impl Fn(&str) -> Live) -> Value {
    let mut repos: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for r in items.into_iter().filter(|r| !r.b("archivedAt")) {
        let link = r.at("link");
        let (key, text, rank) = wingman(r);
        let mut task = json!({
            "id": r.s("id"),
            "title": r.s("title"),
            "wingman": { "key": key, "text": text },
        });
        let mut open = Vec::new();
        agent(&mut task, "worker", link.s("pane"), &live, &mut open);
        agent(&mut task, "reviewer", link.at("reviewer").s("pane"), &live, &mut open);
        let waiting = open.iter().any(|(w, _)| *w);
        task["attention"] = json!(rank * 2 + u8::from(waiting));
        task["focus"] = json!(open.iter().find(|(w, _)| *w).or(open.first()).map(|(_, p)| p.clone()));
        repos.entry(r.s("repo").to_string()).or_default().push(task);
    }
    Value::Array(repos.into_iter().map(|(repo, tasks)| json!({ "repo": repo, "tasks": tasks })).collect())
}

/// The title each open agent tab of the board shows: the mark of its task's state (the board's own mark, `tone::mark`), then
/// the tab's name as the window opened it. An archived task's tabs show the name alone, so no tab keeps a state that is over.
/// `tab_of` gives a board pane's Tern pane number and that name, or None when the board did not name its tab (or it is not
/// open). The name is never read back from Tern, so marks never stack up.
pub fn tab_titles<'a>(items: impl IntoIterator<Item = &'a Obj>, tab_of: impl Fn(&str) -> Option<(String, String)>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for r in items {
        let archived = r.b("archivedAt");
        let link = r.at("link");
        for stable in [link.s("pane"), link.at("reviewer").s("pane")] {
            if stable.is_empty() { continue; }
            if let Some((real, name)) = tab_of(stable) {
                out.push((real, if archived { name } else { format!("{} {name}", super::tone::mark(r)) }));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::state::Rec;

    fn task(id: &str, repo: &str, link: Value, extra: Value) -> Rec {
        let mut o = obj(json!({ "id": id, "title": format!("Task {id}"), "repo": repo, "state": "working", "stage": "working", "link": link }));
        for (k, v) in extra.as_object().cloned().unwrap_or_default() { o.insert(k, v); }
        Rec::new(o)
    }
    fn proj(items: &[Rec]) -> Value {
        projection(items.iter().map(|r| &**r), open)
    }
    fn open(p: &str) -> Live {
        match p {
            "tp1" => Live { pane: Some("7".into()), omp: Some("working") },
            "tp3" => Live { pane: Some("9".into()), omp: None },
            _ => Live { pane: None, omp: None },
        }
    }

    #[test]
    fn tasks_are_grouped_by_repo_in_name_order_with_their_worker_and_reviewer() {
        let items = vec![
            task("b/2", "beta", json!({ "pane": "tp3" }), json!({})),
            task("a/1", "alpha", json!({ "pane": "tp1", "reviewer": { "pane": "tp9" } }), json!({})),
            task("a/3", "alpha", json!({}), json!({ "state": "done", "stage": "done" })),
        ];
        let p = proj(&items);
        assert_eq!(p.as_array().unwrap().len(), 2);
        assert_eq!(p[0]["repo"], json!("alpha"));
        assert_eq!(p[0]["tasks"][0]["id"], json!("a/1"));
        assert_eq!(p[0]["tasks"][0]["worker"], json!({ "stable": "tp1", "pane": "7", "omp": "working" }));
        assert_eq!(p[0]["tasks"][0]["reviewer"], json!({ "stable": "tp9", "pane": null, "omp": null }), "a reviewer whose tab is not open has no pane and no live state");
        assert!(p[0]["tasks"][1].get("worker").is_none() && p[0]["tasks"][1].get("reviewer").is_none(), "a task with no agent has no worker row");
        assert_eq!(p[0]["tasks"][1]["wingman"], json!({ "key": "other", "text": "done" }));
        assert_eq!(p[1]["repo"], json!("beta"));
        assert_eq!(p[1]["tasks"][0]["worker"], json!({ "stable": "tp3", "pane": "9", "omp": null }), "an open pane whose state is not fresh has no live state");
    }

    #[test]
    fn agent_tabs_get_their_task_mark_before_their_own_name_and_only_named_open_tabs_are_titled() {
        let items = vec![
            task("a/1", "alpha", json!({ "pane": "tp1", "reviewer": { "pane": "tp9" } }), json!({ "state": "done", "stage": "done" })),
            task("a/2", "alpha", json!({ "pane": "tp2" }), json!({})),
            task("a/3", "alpha", json!({ "pane": "tp3" }), json!({ "archivedAt": 5, "state": "done", "stage": "done" })),
        ];
        let tabs = |p: &str| match p {
            "tp1" => Some(("7".to_string(), "Agent A (omp)".to_string())),
            "tp9" => Some(("9".to_string(), "Reviewer #1 (omp)".to_string())),
            "tp2" => None,
            "tp3" => Some(("11".to_string(), "Agent (omp)".to_string())),
            _ => None,
        };
        let got = tab_titles(items.iter().map(|r| &**r), tabs);
        assert_eq!(got, vec![("7".to_string(), "✓ Agent A (omp)".to_string()), ("9".to_string(), "✓ Reviewer #1 (omp)".to_string()), ("11".to_string(), "Agent (omp)".to_string())], "the worker and the reviewer carry the task's mark; an archived task's tab drops the mark; an unnamed tab is left alone");
    }

    #[test]
    fn archived_tasks_are_left_out_and_a_task_without_a_repo_is_kept_under_an_empty_name() {
        let items = vec![
            task("x/1", "alpha", json!({}), json!({ "archivedAt": 5 })),
            task("n/1", "", json!({}), json!({})),
        ];
        let p = proj(&items);
        assert_eq!(p.as_array().unwrap().len(), 1, "the archived task is gone with its repo");
        assert_eq!(p[0]["repo"], json!(""));
        assert_eq!(p[0]["tasks"][0]["id"], json!("n/1"));
    }

    #[test]
    fn tern_states_are_shown_in_the_sidebar_words_and_others_are_not_guessed() {
        assert_eq!(omp_word("working"), Some("working"));
        assert_eq!(omp_word("waiting_input"), Some("waiting"));
        assert_eq!(omp_word("idle"), Some("idle"));
        assert_eq!(omp_word("exited"), None, "a state the sidebar does not know is no state");
    }

    #[test]
    fn wingman_states_are_told_apart_by_the_board_s_own_fields() {
        let w = |extra: Value| { let r = task("w/1", "alpha", json!({}), extra); let (k, t, _) = wingman(&r); (k, t) };
        assert_eq!(w(json!({ "state": "working", "stage": "working" })), ("working", "working".into()));
        assert_eq!(w(json!({ "state": "blocked", "kind": "permission", "stage": "pushing" })), ("approval", "needs approval".into()));
        assert_eq!(w(json!({ "state": "blocked", "kind": "permission", "stage": "approval" })), ("ready", "ready for review".into()));
        assert_eq!(w(json!({ "state": "blocked", "kind": "permission", "stage": "approval", "review": { "score": 2, "recommend": false } })), ("failed-review", "failed review".into()));
        assert_eq!(w(json!({ "state": "working", "stage": "reviewing", "reviewRound": 2 })), ("review", "review round 2".into()));
        // A reviewer that needs you is the board's "needs you", not a review round.
        assert_eq!(w(json!({ "state": "blocked", "stage": "reviewneeds", "reviewRound": 2 })), ("other", "needs you".into()));
        // A failed merge or a branch behind main is shown as failed, not as needing approval.
        assert_eq!(w(json!({ "state": "blocked", "kind": "permission", "stage": "approval", "mergeFailed": true })), ("wrong", "went wrong".into()));
        assert_eq!(w(json!({ "state": "blocked", "kind": "permission", "stage": "approval", "syncBlocked": true })), ("behind", "behind main".into()));
        assert_eq!(w(json!({ "state": "blocked", "kind": "permission", "stage": "approval", "prState": "failing" })), ("wrong", "went wrong".into()));
        // A queued task is queued, not working; a plan and a pick say what the board says.
        assert_eq!(w(json!({ "state": "working", "stage": "queued" })), ("other", "waiting for a free slot".into()));
        assert_eq!(w(json!({ "state": "blocked", "stage": "plan" })), ("other", "plan ready".into()));
        assert_eq!(w(json!({ "state": "blocked", "stage": "pick" })), ("other", "pick one".into()));
    }

    #[test]
    fn a_task_needs_you_by_its_wingman_state_first() {
        let rank = |extra: Value| { let r = task("w/1", "alpha", json!({}), extra); wingman(&r).2 };
        assert_eq!(rank(json!({ "state": "blocked", "kind": "permission", "stage": "approval", "review": { "score": 2, "recommend": false } })), 4, "a failed review is the most urgent");
        assert_eq!(rank(json!({ "state": "blocked", "kind": "permission", "stage": "approval", "mergeFailed": true })), 4);
        assert_eq!(rank(json!({ "state": "blocked", "kind": "permission", "stage": "approval" })), 3, "ready for review waits for your yes");
        assert_eq!(rank(json!({ "state": "blocked", "stage": "pick" })), 3);
        assert_eq!(rank(json!({ "state": "working", "stage": "working" })), 0);
        assert_eq!(rank(json!({ "state": "done", "stage": "done" })), 0);
    }

    #[test]
    fn the_projection_orders_attention_by_wingman_state_then_a_waiting_agent_and_focuses_the_one_that_waits() {
        // tp1: a working worker (open, omp working); tp3: an open worker waiting on you; tp4: an idle open worker.
        let live = |p: &str| match p {
            "tp1" => Live { pane: Some("7".into()), omp: Some("working") },
            "tp3" => Live { pane: Some("9".into()), omp: Some("waiting") },
            "tp4" => Live { pane: Some("11".into()), omp: Some("idle") },
            _ => Live { pane: None, omp: None },
        };
        let items = vec![
            task("a/1", "alpha", json!({ "pane": "tp1" }), json!({})),
            task("a/2", "alpha", json!({ "pane": "tp3" }), json!({ "state": "blocked", "kind": "permission", "stage": "approval" })),
            task("a/3", "alpha", json!({ "pane": "tp4", "reviewer": { "pane": "tp5" } }), json!({ "state": "working", "stage": "working" })),
        ];
        let p = projection(items.iter().map(|r| &**r), live);
        let t = &p[0]["tasks"];
        assert_eq!(t[0]["attention"], json!(0), "a working task nobody waits on needs nothing");
        assert_eq!(t[0]["focus"], json!("7"));
        assert_eq!(t[1]["attention"], json!(7), "ready for review (3 twice) plus a waiting worker (one)");
        assert_eq!(t[1]["focus"], json!("9"), "the agent that waits on you is the one focused");
        assert_eq!(t[2]["attention"], json!(0), "an idle worker is no attention");
        assert_eq!(t[2]["focus"], json!("11"), "the first open agent is focused when none waits");
        let none = projection(items[2..].iter().map(|r| &**r), |_| Live { pane: None, omp: None });
        assert_eq!(none[0]["tasks"][0]["focus"], json!(null), "a task with no open tab has nothing to focus");
    }

    #[test]
    fn a_waiting_agent_alone_makes_a_task_a_jump_target() {
        // Wingman rank 0 (working), but its open worker waits on you: the native state alone is attention 1, and it is focused.
        let live = |p: &str| match p {
            "tp1" => Live { pane: Some("7".into()), omp: Some("waiting") },
            _ => Live { pane: None, omp: None },
        };
        let items = vec![task("a/1", "alpha", json!({ "pane": "tp1" }), json!({ "state": "working", "stage": "working" }))];
        let p = projection(items.iter().map(|r| &**r), live);
        let t = &p[0]["tasks"][0];
        assert_eq!(t["attention"], json!(1), "rank 0 twice is 0, plus one for the waiting agent");
        assert_eq!(t["focus"], json!("7"), "the waiting agent's pane is what the jump focuses");
    }
}
