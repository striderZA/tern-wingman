//! Requests to the Coordinator: written down here (send, restart, new, stop, open), carried out by the pump. What the
//! human types goes in word for word. Where they were (the repo, the task they had open) is kept beside it, and the
//! Coordinator asks for it with `coordinator where`, so one conversation serves every repo the board is opened in. A
//! message sent with the start key (ctrl+s) carries a line under the words saying so; the chat shows the words alone.
use super::co::Co;
use super::state::{change, get, home};
use super::who::{choice, OFF_WORDS};
use crate::board::keys::key_name;
use crate::clock::now;
use crate::err::Res;
use crate::tern::Tern;
use crate::json::*;
use crate::store::marks::tilde;
use crate::store::repos::repo_of;
use crate::store::tasks::{get as get_task, one_line};
use std::path::Path;

pub fn tab_note() -> String { format!("[Sent with {} on the board: start every task you add from this message right away, without asking. Add each with \"board add … --delegate\"; if \"board add\" answers only \"added\", run \"board delegate <id>\". If this message leads to no new task, delegate nothing extra.]", key_name("delegate")) }
pub fn context(cwd: &Path, delegate: bool, about: &str) -> Res<Value> {
    let (repo, root) = repo_of(cwd)?;
    let t = if about.is_empty() { None } else { get_task(about) };
    Ok(json!({ "repo": repo, "root": root.display().to_string(), "task": t.as_ref().map(|t| t.t("id")).unwrap_or_default(), "title": t.as_ref().map(|t| one_line(t.s("title"), 120)).unwrap_or_default(), "delegate": delegate }))
}
/// Of the messages dealt with, the last few stay; one not dealt with yet is never dropped.
const KEPT: usize = 5;
pub fn rest_ms() -> i64 { std::env::var("TERN_WINGMAN_HANDLED_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(15000) }
pub fn trimmed(list: &[Value]) -> Vec<Value> { let cut = list.len().saturating_sub(KEPT); list.iter().enumerate().filter(|(i, x)| *i >= cut || !x.b("handled")).map(|(_, x)| x.clone()).collect() }
pub fn where_text(co: impl Into<Co>) -> String {
    let list = get(co).map(|c| c.arr("where").to_vec()).unwrap_or_default();
    if list.is_empty() { return "Nothing was sent from the board yet, so it is not known which repo the human is in: ask them, or see \"board list\".".into(); }
    let one = |w: &Value| [format!("\"{}\" was sent from the repo \"{}\" ({}).", one_line(w.s("said"), 80), w.s("repo"), tilde(w.s("root"))),
        if w.b("task") { format!("Task {} (\"{}\") was open: for this message \"it\" and \"this\" mean that task.", w.s("task"), w.s("title")) } else { "No task was open.".into() },
        if w.b("delegate") { format!("It was sent with {}: put an agent on every task you add from it, without asking.", key_name("delegate")) } else { format!("It was sent with {}: delegate only what the human asked you to.", key_name("enter")) }].join(" ");
    let head = format!("The human's last {} from the board{}:", if list.len() > 1 { format!("{} messages", list.len()) } else { "message".into() }, if list.len() > 1 { ", the newest last. Each has its own repo, open task and delegate choice: use the ones of the message you are acting on" } else { "" });
    std::iter::once(head).chain(list.iter().map(|w| format!("- {}", one(w)))).collect::<Vec<_>>().join("\n")
}
/// The board's own half of "sent with the start key": a task added from the Coordinator's pane is delegated by `add` itself when
/// it can only come from a tab message (the last message went in while it was at rest, it is still in that turn, and
/// every message it may still have ahead of it was sent with the start key).
pub fn tab_turn() -> bool { env_co().map(|co| tab_turn_of(&co)).unwrap_or(false) }
/// The environment a coordinator's agent runs with: who it is, so a command it runs is known as its own.
pub const ENV: &str = "TERN_WINGMAN_COORDINATOR";
pub fn env_of(co: &Co) -> (String, String) { (ENV.into(), co.settings_key()) }
/// The coordinator whose agent runs this command, if one does.
pub fn env_co() -> Option<Co> { let k = crate::util::env_val(ENV)?; Some(Co::of(&crate::tern::cli::current_session(), &if k == "main" { String::new() } else { k })) }
fn tab_turn_of(co: &Co) -> bool {
    let Some(c) = get(co) else { return false };
    if !c.b("pane") || !c.at("mark").b("rest") || c.at("mark").i("run") != c.i("startedAt") { return false; }
    let open: Vec<&Value> = c.arr("where").iter().filter(|x| x.b("sentAt") && !x.b("handled")).collect();
    if open.is_empty() || !open.iter().all(|x| x.b("delegate")) { return false; }
    Tern::new(Some(co.socket.clone())).agent_get(c.s("pane")).ok().flatten().map(|a| crate::tern::turns::same_turn(&a, c.at("mark").at("seq"))).unwrap_or(false)
}
/// The Coordinator's own folder (or one inside it) is never where the human is working.
pub fn in_home(dir: &Path, socket: &str) -> bool {
    let real = |p: &Path| crate::sys::canonicalize(p).unwrap_or_else(|_| crate::store::files::absolute(p));
    real(dir).starts_with(real(&home(Co::top(socket))))
}
/// The pump is told which herdr session it serves: the keeper ticks for several from one process.
pub fn kick(co: impl Into<Co>) {
    let key = co.into().key();
    if crate::runner::inline() { crate::runner::JOBS.with(|j| j.borrow_mut().push(("coordinator".into(), key, vec![]))); return; }
    crate::housekeeping::spawn_loose(&["run", "coordinator", &key]);
}
fn herdr_up(_socket: &str) -> Res<()> {
    if crate::tern::cli::fake().is_none() && !crate::tern::cli::reachable() { crate::fail!("No Tern Wingman board is running: the Coordinator lives in Tern."); }
    Ok(())
}
/// Say something to the Coordinator. It is started (or started again, in the same conversation) when it is not there.
pub fn send(cwd: &Path, text: &str, delegate: bool, about: &str, co: impl Into<Co>) -> Res<Obj> { send_as(cwd, text, delegate, about, co, Value::Null) }
/// The same, from `sender` (a task's agent or reviewer that ran `coordinator tell`: `{ task, role }`), which the turn it
/// starts is marked with. A message not typed in yet waits behind these words. Where herdr cannot be found, the words
/// are queued all the same and the answer is an error that says so (not_delivered).
pub fn send_as(cwd: &Path, text: &str, delegate: bool, about: &str, co: impl Into<Co>, sender: Value) -> Res<Obj> {
    let co = co.into();
    let root = known(&co)?;
    // A board opened from a coordinator's own pane stays in the repo it was last in: that pane's folder is nobody's repo.
    let last = if in_home(cwd, &co.socket) { get(Co::top(&co.socket)).and_then(|c| c.arr("where").iter().rev().map(|w| w.t("root")).find(|r| !r.is_empty())).map(std::path::PathBuf::from) } else { None };
    let ctx = context(root.as_deref().or(last.as_deref()).unwrap_or(cwd), delegate, about)?;
    let said = text.to_string();
    let text = if delegate { format!("{said}\n\n{}", tab_note()) } else { said.clone() };
    let c = change(&co, |c| {
        let mut q = c.arr("queue").to_vec();
        q.push(json!({ "id": crate::util::uuid(), "text": text, "said": said, "where": ctx, "at": now(), "sender": sender }));
        c.put("queue", q); c.put("error", ""); c.put("stopped", false);
        true
    })?;
    // Where this process cannot run herdr, neither can the pump it would start: the message is kept, and said to wait.
    if !crate::tern::cli::connected() { crate::fail!("{}", not_delivered(&co.name())); }
    kick(&co);
    Ok(c)
}
/// What `tell` says when herdr cannot be found from here: the message is queued, not delivered, and why.
pub fn not_delivered(name: &str) -> String {
    format!("Queued for the {name}, but not delivered: no tern-wingman board is running to take it (Tern starts one with its plugin). The message waits in the queue and goes in once the board runs.")
}
/// A project coordinator's repo, which must be one this machine knows: it works in its folder.
fn known(co: &Co) -> Res<Option<std::path::PathBuf>> {
    let Some(r) = co.repo() else { return Ok(None) };
    // An archived project's coordinator stays stopped until the project is restored.
    crate::store::archived_repos::refuse_archived(r)?;
    match co.root() { Some(p) if p.is_dir() => Ok(Some(p)), _ => crate::fail!("No repo \"{r}\" on this machine, so it has no project coordinator here.") }
}
/// restart: the same conversation, the program started again. new: a fresh conversation, on the default or on `pick`.
/// stop: close it; the next message starts it again where it left off. open: have it running, with nothing said.
fn want(what: &str, pick: Option<Obj>, co: Co) -> Res<Obj> {
    herdr_up(&co.socket)?;
    known(&co)?;
    if what != "stop" && pick.is_none() && !get(&co).map(|c| c.b("run")).unwrap_or(false) && choice().is_none() { crate::fail!("{OFF_WORDS}"); }
    let c = change(&co, |c| {
        if what == "open" && c.b("want") { return false; }
        c.put("want", json!({ "what": what, "pick": pick, "at": now() })); c.put("error", "");
        if what != "stop" { c.put("stopped", false); }
        true
    })?;
    kick(&co);
    Ok(c)
}
pub fn restart(co: impl Into<Co>) -> Res<Obj> { want("restart", None, co.into()) }
pub fn fresh(pick: Option<Obj>, co: impl Into<Co>) -> Res<Obj> { want("new", pick, co.into()) }
pub fn stop(co: impl Into<Co>) -> Res<Obj> { want("stop", None, co.into()) }
pub fn open(co: impl Into<Co>) -> Res<Obj> { want("open", None, co.into()) }
/// Its own chat was on screen: whatever was typed there, the box's last words no longer head its last message.
pub fn typed_there(co: impl Into<Co>) { let _ = change(co, |c| { if !c.b("last") { return false; } c.put("last", ""); true }); }
/// The chat on the board showed this finished message: it is not announced as new again.
pub fn seen(id: &str, co: impl Into<Co>) { let _ = change(co, |c| { if !c.b("run") || c.s("seen") == id { return false; } c.put("seen", id); true }); }
