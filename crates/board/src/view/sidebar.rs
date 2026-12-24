//! The repo sidebar's data: the board's live tasks as repo → task → worker and reviewer, each agent's pane by its Tern pane
//! number once its tab is open. Each task carries its Wingman status, and each agent Tern's live state of its omp, kept
//! apart: the two are different facts and the sidebar shows both. It is read from the tasks the board already has, and sent
//! to the plugin's window half, which lists it in Tern's sidebar and focuses a pane when it is clicked. Nothing here creates,
//! moves, renames or closes a session, a tab or a worktree, and nothing here changes a task.
use crate::json::*;
use crate::shown::states::{failed_review, in_review, reviewing, standing};
use std::collections::BTreeMap;

/// What the board knows of one agent's pane: its Tern pane number once its tab is open, and Tern's live state of its omp
/// when that is known fresh (serve decides that: `omp` is None for a pane that is not open or a state that is not heard).
pub struct Live { pub pane: Option<String>, pub omp: Option<&'static str> }

/// Tern's agent state in the sidebar's words: omp working, waiting for input, or idle. Any other state is not shown: the
/// sidebar does not guess one.
pub fn omp_word(state: &str) -> Option<&'static str> {
    match state { "working" => Some("working"), "waiting_input" => Some("waiting"), "idle" => Some("idle"), _ => None }
}

/// A task's Wingman status: a key (the row's style) and the words that say it. The review and approval states come first,
/// as the board's own list has them; then working; else the one list's standing (to do, done, asks you, ...).
pub fn wingman(r: &Obj) -> (&'static str, String) {
    if failed_review(r) { return ("failed-review", "failed review".into()); }
    if in_review(r) { return ("ready", "ready for review".into()); }
    if reviewing(r) { return ("review", format!("review round {}", tw_core::store::reviews::review_round(r).max(1))); }
    if r.s("state") == "blocked" && r.s("kind") == "permission" { return ("approval", "needs approval".into()); }
    if r.s("state") == "working" { return ("working", "working".into()); }
    ("other", standing(r))
}

/// One agent of a task: the board's own pane id (`tp…`), its Tern pane number (null until it is open) and its live omp state.
fn agent(stable: &str, live: &impl Fn(&str) -> Live) -> Value {
    let l = live(stable);
    json!({ "stable": stable, "pane": l.pane, "omp": l.omp })
}

/// The projection: the repos in name order, each with its live tasks in the board's order. `live` maps a board pane id to
/// its Tern pane and live state. An archived task is left out, a task with no repo is kept under "".
pub fn projection<'a>(items: impl IntoIterator<Item = &'a Obj>, live: impl Fn(&str) -> Live) -> Value {
    let mut repos: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for r in items.into_iter().filter(|r| !r.b("archivedAt")) {
        let link = r.at("link");
        let (key, text) = wingman(r);
        let mut task = json!({
            "id": r.s("id"),
            "title": r.s("title"),
            "wingman": { "key": key, "text": text },
        });
        if !link.s("pane").is_empty() {
            task["worker"] = agent(link.s("pane"), &live);
        }
        if !link.at("reviewer").s("pane").is_empty() {
            task["reviewer"] = agent(link.at("reviewer").s("pane"), &live);
        }
        repos.entry(r.s("repo").to_string()).or_default().push(task);
    }
    Value::Array(repos.into_iter().map(|(repo, tasks)| json!({ "repo": repo, "tasks": tasks })).collect())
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
        let w = |extra: Value| { let r = task("w/1", "alpha", json!({}), extra); wingman(&r) };
        assert_eq!(w(json!({ "state": "working", "stage": "working" })), ("working", "working".into()));
        assert_eq!(w(json!({ "state": "blocked", "kind": "permission", "stage": "pushing" })), ("approval", "needs approval".into()));
        assert_eq!(w(json!({ "state": "blocked", "kind": "permission", "stage": "approval" })), ("ready", "ready for review".into()));
        assert_eq!(w(json!({ "state": "blocked", "kind": "permission", "stage": "approval", "review": { "score": 2, "recommend": false } })), ("failed-review", "failed review".into()));
        assert_eq!(w(json!({ "state": "working", "stage": "reviewing", "reviewRound": 2 })), ("review", "review round 2".into()));
    }
}
