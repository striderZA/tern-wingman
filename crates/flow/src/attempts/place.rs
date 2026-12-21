//! Where an attempt works: a worktree and a branch of its own (`feat/12a-…`), and a tab of its own (`Agent A`) in the
//! task's one space. The first attempt to start makes that space with its worktree; each later one gets a worktree
//! beside it (the same folder of worktrees, delegate/worktree.rs) and a tab in the same space.
use crate::delegate::worktree::{add_worktree, worktree_dir};
use crate::err::Res;
use crate::tern::Tern;
use crate::json::*;
use crate::store::files::{board_env, with_lock_wait};
use crate::store::repos::cwd_of;
use crate::store::tasks::{get, update_wait, Change, Task};
use std::path::Path;

/// Makes the attempt's worktree on `branch` from `from`, and opens its tab in the task's space (or the space itself, for
/// the first attempt). Answers { workspace, tab, root_pane }. One attempt at a time per task: two that start together
/// must not both make the space.
pub fn open_place(api: &Tern, root: &Path, t: &Task, branch: &str, from: &str) -> Res<Value> {
    with_lock_wait(&format!("space:{}", t.s("attemptOf")), 180000, || {
        let p = get(t.s("attemptOf"));
        let dir = worktree_dir(root, t).display().to_string();
        let space = p.as_ref().filter(|p| p.at("link").b("workspace")).and_then(|p| api.workspace_get(p.at("link").s("workspace")));
        let Some(space) = space else {
            let label: String = p.as_ref().map(|p| p.t("title")).unwrap_or_else(|| t.t("title")).chars().take(60).collect();
            add_worktree(root, Path::new(&dir), branch, from)?;
            let res = api.workspace_create(&dir, &label, &board_env())?;
            let ws = res.at("workspace").t("workspace_id");
            update_wait(t.s("attemptOf"), 10000, |p| { p.obj_mut("link").put("workspace", ws.clone()); p.obj_mut("link").put("ownsWorkspace", true); Ok(Change::Write) })?;
            return Ok(res);
        };
        add_worktree(root, Path::new(&dir), branch, from)?;
        let ws = space.t("workspace_id");
        let r = api.tab_create(&ws, &dir, &crate::names::agent_tab(Some(t)), &board_env())?;
        let tab = if r.at("tab").b("tab_id") { r.at("tab").t("tab_id") } else { r.at("root_pane").t("tab_id") };
        let pane = if r.at("root_pane").is_object() { Some(r.at("root_pane").clone()) } else { api.panes(Some(&ws))?.into_iter().find(|x| x.s("tab_id") == tab) };
        let Some(pane) = pane else { if !tab.is_empty() { api.tab_close(&tab); } crate::fail!("herdr opened no terminal for attempt {}", t.s("letter")) };
        Ok(json!({ "workspace": { "workspace_id": ws }, "tab": { "tab_id": if tab.is_empty() { pane.t("tab_id") } else { tab } }, "root_pane": pane }))
    })
}
/// A tab for an attempt whose terminal is gone, in the task's space, in its own worktree.
pub fn reopen_place(api: &Tern, t: &Task) -> Res<Option<Value>> {
    let ws = if t.at("link").b("workspace") { t.at("link").t("workspace") } else { get(t.s("attemptOf")).map(|p| p.at("link").t("workspace")).unwrap_or_default() };
    if ws.is_empty() || api.workspace_get(&ws).is_none() { return Ok(None); }
    let r = api.tab_create(&ws, &cwd_of(t).display().to_string(), &crate::names::agent_tab(Some(t)), &board_env())?;
    if r.at("root_pane").is_object() { return Ok(Some(r.at("root_pane").clone())); }
    Ok(api.panes(Some(&ws))?.into_iter().find(|x| x.s("tab_id") == r.at("tab").s("tab_id")))
}
