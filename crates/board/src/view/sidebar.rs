//! The repo sidebar's data: the board's live tasks as repo → task → worker and reviewer, each agent's pane by its Tern pane
//! number once its tab is open. It is read from the tasks the board already has, and sent to the plugin's window half, which
//! lists it in Tern's sidebar and focuses a pane when it is clicked. Nothing here creates, moves, renames or closes a session,
//! a tab or a worktree: a row names a pane the board opened, and that is all.
use crate::json::*;
use crate::shown::states::{group_of, standing};
use std::collections::BTreeMap;

/// One agent of a task: the board's own pane id (`tp…`), and the Tern pane number of its tab (null until it is open).
fn agent(stable: &str, real: &impl Fn(&str) -> Option<String>) -> Value {
    json!({ "stable": stable, "pane": real(stable) })
}

/// The projection: the repos in name order, each with its live tasks in the board's order. `real` maps a board pane id to
/// the Tern pane number it is bound to (Reg::pane). An archived task is left out, a task with no repo is kept under "".
pub fn projection<'a>(items: impl IntoIterator<Item = &'a Obj>, real: impl Fn(&str) -> Option<String>) -> Value {
    let mut repos: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for r in items.into_iter().filter(|r| !r.b("archivedAt")) {
        let link = r.at("link");
        let mut task = json!({
            "id": r.s("id"),
            "title": r.s("title"),
            "group": group_of(r),
            "standing": standing(r),
        });
        if !link.s("pane").is_empty() {
            task["worker"] = agent(link.s("pane"), &real);
        }
        if !link.at("reviewer").s("pane").is_empty() {
            task["reviewer"] = agent(link.at("reviewer").s("pane"), &real);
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
    fn open(p: &str) -> Option<String> {
        match p { "tp1" => Some("7".into()), "tp3" => Some("9".into()), _ => None }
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
        assert_eq!(p[0]["tasks"][0]["worker"], json!({ "stable": "tp1", "pane": "7" }));
        assert_eq!(p[0]["tasks"][0]["reviewer"], json!({ "stable": "tp9", "pane": null }), "a reviewer whose tab is not open has no pane yet");
        assert!(p[0]["tasks"][1].get("worker").is_none() && p[0]["tasks"][1].get("reviewer").is_none(), "a task with no agent has no worker row");
        assert_eq!(p[0]["tasks"][1]["group"], json!("done"));
        assert_eq!(p[1]["repo"], json!("beta"));
        assert_eq!(p[1]["tasks"][0]["worker"], json!({ "stable": "tp3", "pane": "9" }));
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
}
