//! What the board reads, read away from the keyboard: by the loader, once a second and after anything you did, on a
//! thread of its own. The board's state takes it in as one event, so a key press never waits for a file or git.
//! A task the board looks closer at (the selected one) has a `snap` of what only a closer look gives: its settings and
//! where each comes from, its conversation, its plan.
use crate::flow::{talk::task_talk, task::is_agent_task};
use crate::json::*;
use crate::store::{automations::automations, keys::{repo_keys, Keys}, marks::tilde, repos::{branch_of, can_worktree, folder_of, known_repos, repo_of}, settings::{lookup::{in_repo, setting, Scope}, show::{problems, problems_in, rows}}};
use std::collections::BTreeMap;
use crate::automations::{list as l, show::{firings, row_of}};
use tw_core::tern::cli::current_session;

/// What the board shows of one coordinator (flow/coordinator/look.rs): the top-level Coordinator's (`to` empty) or a
/// project's (`project:<repo>`).
#[derive(Clone, Debug, Default)]
pub struct CoLine {
    pub to: String, pub name: String,
    /// none, starting, working, blocked, idle, exited.
    pub state: String,
    /// Its latest message, what you sent it that it has not answered, what it asks you, its error, how many messages wait.
    pub said: String, pub sent: String, pub asks: String, pub error: String, pub queue: usize,
    /// The program it runs, when it began its turn (ms, 0 none), when it last said something (ms, 0 never).
    pub kind: String, pub began: i64, pub at: i64,
    /// The conversation: the last things said, oldest first (who, text).
    pub talk: Vec<(bool, String)>,
}
#[derive(Clone, Debug, Default)]
pub struct Data {
    /// Every coordinator that has been talked to, and the top-level one always.
    pub coords: Vec<CoLine>,
    /// A Coordinator can take your words: it is on (`coordinator.agent`) and its program is installed.
    pub ready: bool,
    /// This machine's tasks, archived ones too, as rows.
    pub items: Vec<crate::board::state::Rec>,
    /// This machine's automations, each with what its row and panel show (`shown`).
    pub autos: Vec<Obj>,
    pub keys: Keys, pub repos: Vec<String>, pub roots: BTreeMap<String, String>, pub session: String, pub notify: String,
    /// The known repos that keep their heading by repo with no task in view (`used_lately`).
    pub lately: Vec<String>,
    /// This machine's archived projects (store/archived_repos.rs): off the board, each a heading in the archive.
    pub archived: Vec<String>,
    /// Which of this machine's projects are pinned (store/pins.rs): a mark on their rows, and the Pinned filter.
    pub pins: crate::store::pins::Pins,
    /// The repo the board is in (where it was opened, or where a draft was typed), its folder, and the tasks' file.
    pub repo: String, pub repo_root: String,
    /// This machine's name, for its row on the board.
    pub host: String,
    /// The approve action asked this board to ask about a task; a line the board key left for this board.
    pub approve: String,
    /// Your settings ("") or your entry for a repo, while the settings page shows them: which, and its rows and problems.
    pub mine: Option<(String, Value)>,
    /// The skills the text box offers while a draft could start one (skills.rs): whose (`Wants::skills`), and the list.
    pub skills: Option<(String, Vec<crate::agents::skills::Skill>)>,
    pub loaded: bool,
    /// Which read this is (`reads_started`), counted from the program's start.
    pub seq: u64,
}
/// What the board wants a closer look at. `mine`: your settings (`Some("")`) or your entry for a repo, for the
/// settings page. `skills`: whose skills the text box offers ("" none: update/skills.rs).
#[derive(Clone, Debug, Default)]
pub struct Wants { pub ids: Vec<String>, pub cwd: String, pub own_pane: String, pub mine: Option<String>, pub skills: String }

/// The repo the board is in, worked out once for each folder: a busy lock keeps what was known.
pub fn repo_here(cwd: &str) -> (String, String) {
    static HERE: std::sync::Mutex<Option<(String, (String, String))>> = std::sync::Mutex::new(None);
    let mut h = HERE.lock().unwrap();
    if let Some((c, r)) = h.as_ref() { if c == cwd && !r.0.is_empty() { return r.clone(); } }
    let r = repo_of(std::path::Path::new(cwd)).map(|(n, p)| (n, p.display().to_string())).unwrap_or_else(|_| h.as_ref().map(|x| x.1.clone()).unwrap_or_default());
    *h = Some((cwd.to_string(), r.clone()));
    r
}
static READS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// How many reads of the tasks have started: a read numbered higher than this began after now, so it sees what was
/// just done.
pub fn reads_started() -> u64 { READS.load(std::sync::atomic::Ordering::SeqCst) }
/// One read of everything. `wants`: the tasks to look at closer.
pub fn load(wants: &Wants) -> Data {
    let seq = READS.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    let mut items: Vec<Obj> = crate::shown::states::rows(true);
    for r in items.iter_mut() { if wants.ids.iter().any(|w| w == r.s("id")) { let s = snap(r); r.put("snap", s); } }
    let now = crate::clock::now();
    let roots: BTreeMap<String, String> = known_repos().iter().map(|(k, v)| (k.clone(), text(v))).collect();
    let archived: Vec<String> = crate::store::archived_repos::archived_repos().keys().cloned().collect();
    // An archived project keeps no row: not for its last use or its automations.
    let lately = used_lately(&items, &roots, now).into_iter().filter(|r| !archived.contains(r)).collect();
    let items = items.into_iter().map(std::sync::Arc::new).collect();
    let autos: Vec<Obj> = automations().into_iter().filter(|a| !archived.iter().any(|r| r == a.s("repo"))).map(|a| shown_auto(a, now)).collect();
    let here = repo_here(&wants.cwd);
    let skills = crate::board::skills::read(&wants.skills);
    let session = current_session();
    let mut coords: Vec<CoLine> = crate::coordinator::state::all(&session).iter().map(co_line).collect();
    // A project the board is in has its coordinator to talk to, before anything was said to it.
    if !here.0.is_empty() && !coords.iter().any(|c| c.to == format!("project:{}", here.0)) { coords.push(co_line(&crate::coordinator::co::Co::project(&session, &here.0))); }
    Data {
        coords, ready: crate::coordinator::who::ready(&session),
        items, autos, keys: repo_keys(), repos: roots.keys().cloned().collect(), roots, lately, archived, pins: crate::store::pins::pins(),
        session: current_session(), notify: setting("board.notify", None).as_str().unwrap_or("").to_string(),
        repo: here.0, repo_root: here.1, host: crate::util::hostname(),
        approve: crate::actions::finish_line::take_approve(&current_session(), &wants.own_pane),
        mine: wants.mine.as_ref().map(|r| (r.clone(), mine(r))), skills, loaded: true, seq,
    }
}
/// How long a repo with no task in view keeps its heading by repo after its last use.
pub const LATELY_DAYS: i64 = 14;
/// The known repos of this machine whose heading by repo shows even with no task in view: those whose folder is still
/// there, with a task (archived ones too) that changed in the last `LATELY_DAYS`. The many old ones a machine collects
/// stay off the list.
pub fn used_lately(items: &[Obj], roots: &BTreeMap<String, String>, now: i64) -> Vec<String> {
    let since = now - LATELY_DAYS * 24 * 3600 * 1000;
    let used = |t: &Obj| ["at", "since", "created", "archivedAt"].iter().map(|k| t.i(k)).max().unwrap_or(0) >= since;
    roots.iter().filter(|(name, folder)| std::path::Path::new(folder.as_str()).is_dir()
        && items.iter().any(|t| t.s("id").split('/').next() == Some(name.as_str()) && used(t)))
        .map(|(name, _)| name.clone()).collect()
}
/// An automation with what its row and its panel show, read here: its firings, newest first, its own settings, every
/// work setting its next task will have, whether its tasks are research only.
pub fn shown_auto(a: Obj, now: i64) -> Obj {
    let rows = l::setting_rows(&a);
    let mut o = a.clone();
    let fired = firings(&a);
    let oldest_first: Vec<Value> = fired.iter().rev().cloned().collect();
    o.put("research", l::research_only(&a));
    o.put("chat", l::chat_only(&a));
    o.put("shown", json!({ "firings": fired.into_iter().take(20).collect::<Vec<_>>(), "own": rows.iter().filter(|x| x.own).map(|x| json!({ "name": x.name, "value": x.value, "own": true })).collect::<Vec<_>>(),
        "settings": rows.iter().map(|x| x.json()).collect::<Vec<_>>() }));
    o.put("rowNow", serde_json::to_value(row_of(&a, now, Some(&oldest_first))).unwrap_or(Value::Null));
    o
}
/// Your settings (`repo` "") or your entry for a repo, as `show` and `show --repo` read them: every row, and what is
/// not counted.
pub fn mine(repo: &str) -> Value {
    let scope = if repo.is_empty() { Scope::you() } else { Scope::repo(repo) };
    json!({ "settings": rows(&scope).iter().map(|r| r.json()).collect::<Vec<_>>(), "problems": problems_in(&scope) })
}
/// A closer look at one task of this machine.
pub fn snap(t: &Obj) -> Value {
    let folder = folder_of(t.s("id"));
    let tree = if t.b("worktree") && std::path::Path::new(t.s("worktree")).exists() { t.t("worktree") } else { String::new() };
    let live = is_agent_task(t) && !t.b("archivedAt");
    let talk = if live { task_talk(t, 12, 20000) } else { Value::Null };
    let plan = if t.at("plan").b("at") { crate::plan::read_plan(t) } else { String::new() };
    let at = if tree.is_empty() { folder.clone() } else { tree.clone().into() };
    json!({ "talk": talk, "plan": plan, "landsOn": if t.s("stage") == "approval" { json!(crate::sync::lands_on(t)) } else { Value::Null },
        "folder": tilde(&folder.display().to_string()), "root": folder.display().to_string(), "tree": tilde(&tree), "treePath": tree, "branch": branch_of(&at),
        "settings": rows(&Scope::task(t)).iter().map(|r| r.json()).collect::<Vec<_>>(), "problems": problems(Some(t)), "canWorktree": can_worktree(&folder), "repo": in_repo(t),
        "worktreeGone": t.b("worktree") && tree.is_empty() })
}

/// One coordinator as the board shows it.
fn co_line(co: &crate::coordinator::co::Co) -> CoLine {
    let v = crate::coordinator::look::look(co);
    CoLine { to: co.to(), name: co.name(), state: v.state.clone(), said: v.said.clone(), sent: v.sent.clone(), asks: v.asks.clone(), error: v.error.clone(), queue: v.queue,
        kind: v.run.as_ref().map(|r| r.t("kind")).unwrap_or_default(), began: v.began, at: v.at, talk: v.talk.iter().map(|m| (m.you, m.text.clone())).collect() }
}
