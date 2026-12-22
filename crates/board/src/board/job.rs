//! What the board asks to be done, done away from the keyboard: each job runs on a thread of its own and answers with
//! what to say and what follows (`Done`). A job carries the words the board says when it worked, worked out where the
//! key was pressed (the task's name as its row has it), so this file only does and reports.
use crate::actions::{archive, filing, finish_line, limits, start, talk};
use crate::json::*;
use crate::shown::ink::Ink;
use crate::store::settings::{change::{set_value, unset_value}, lookup::Scope, places::write_yours};
use super::state::Whose;

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    /// A message to a task's agent (or one that starts it). `fresh`: the task had no agent yet.
    Tell { id: String, text: String, fresh: bool },
    /// `now`: a task that waits for others (after.rs) starts without waiting.
    Delegate { id: String, name: String, now: bool },
    Approve { id: String, seen: Option<(Value, Value)>, anyway: bool },
    FinishAnyway { id: String }, Retry { id: String }, CarryOn { id: String },
    SendFailure { id: String }, SendError { id: String }, SendReview { id: String },
    Stop { id: String, said: String },
    Pin { id: String, name: String, key: String },
    /// One of this machine's projects pinned (`on`) or unpinned.
    PinPlace { repo: String, on: bool },
    Archive { id: String, said: String }, Restore { id: String, said: String },
    Clear { id: String, name: String },
    Pick { id: String, letter: String },
    /// Words for a coordinator (`to`: "" the Coordinator, or `project:<repo>`), with where you were: the folder, and the
    /// task that was selected (`about`). `delegate`: sent with the start key, so what it adds gets an agent at once.
    Ask { to: String, cwd: String, text: String, delegate: bool, about: String },
    /// Go into a coordinator's agent: Tern moves to its tab, which is started first when it is not running.
    OpenCoordinator { to: String },
    /// Words typed with no task to talk to: a new task (or, with `delegate`, one an agent starts on).
    Add { cwd: String, text: String, delegate: bool },
    Describe { id: String, text: String },
    AutoTurn { id: String, on: bool }, AutoFire { id: String }, AutoRemove { id: String, name: String },
    /// A setting of a task, an automation, yours or your entry for a repo (`whose`): a value, or none to put it back.
    Set { id: String, name: String, value: Option<String>, whose: Whose },
    /// You left the chat with a task whose chat changed its code: its review need not wait the quiet time.
    ChatLeft { id: String },
    /// A task's link (`what`: its report, its pull request) in this machine's browser; copied where none opens it.
    OpenLink { link: String, what: String },
    FreeSize { pids: Vec<i64> },
    /// Go to the task's agent: Tern focuses its tab.
    OpenAgent { id: String },
    Nothing,
}
impl Job {
    /// The row this job acts on: a task's id (another machine's as `host:id`), an automation's row; "" for the rest.
    pub fn about(&self) -> String {
        match self {
            Job::Tell { id, .. } | Job::Delegate { id, .. } | Job::Approve { id, .. } | Job::FinishAnyway { id } | Job::Retry { id } | Job::CarryOn { id }
            | Job::SendFailure { id } | Job::SendError { id } | Job::SendReview { id } | Job::Stop { id, .. } | Job::Pin { id, .. } | Job::Archive { id, .. }
            | Job::Restore { id, .. } | Job::Clear { id, .. } | Job::Pick { id, .. } | Job::Describe { id, .. } => id.clone(),
            Job::AutoTurn { id, .. } | Job::AutoFire { id } | Job::AutoRemove { id, .. } => format!("auto:{id}"),
            // A project pinned: its row, under the project's heading.
            Job::PinPlace { repo, .. } => format!("co:\tproject:{repo}"),
            _ => String::new(),
        }
    }
    /// Which job this is, to tell two jobs on one row apart: its variant ("Stop").
    pub fn kind(&self) -> String { format!("{self:?}").split([' ', '{', '(']).next().unwrap_or("").to_string() }
}
/// What follows a job, for the board to take in.
#[derive(Clone, Debug, PartialEq)]
pub enum Then {
    /// Select this task (one that was just added).
    Sel(String),
    /// A task was archived: the undo key brings it back.
    Archived(String),
    /// A task left the list (archived, or restored out of the archive): the message says where the selection went.
    Left(String),
    /// Nothing was sent: the words go back into the box, or are put away when the box has others by now.
    Unsent { text: String, to: String },
    /// The board is in herdr's popup and an agent was opened: it closes.
    Leave,
    /// This terminal becomes the agent's until you detach (outside a herdr client).
    Attach { command: String, args: Vec<String>, id: String },
    /// An agent of this machine was opened in herdr, and the board stays where it is.
    Opened(String),
    /// A paste-it-yourself text the first run could not write.
    Paste(String),
    /// The open automation was removed: nothing of it stays open.
    AutoGone,
    /// A setting typed on the settings page was taken: the box it was typed in is emptied. A refused one stays there
    /// to be put right.
    Saved(String),
    /// Copy this to the clipboard of the terminal the board is in (OSC 52).
    Copy(String),
}
/// `about`: the row the job acted on (Job::about), `kind` which job it was (Job::kind); `seen`: how many reads of the tasks had started when it ended, so the
/// board knows which read shows what it did (update/pending.rs).
#[derive(Clone, Debug, PartialEq)]
pub struct Done { pub flash: Option<(String, Ink)>, pub then: Vec<Then>, pub ok: bool, pub about: String, pub kind: String, pub seen: u64 }
/// Done, and nothing to say: it worked.
impl Default for Done { fn default() -> Self { Done { flash: None, then: vec![], ok: true, about: String::new(), kind: String::new(), seen: 0 } } }
impl Done {
    pub fn say(text: impl Into<String>, ink: Ink) -> Done { Done { flash: Some((text.into(), ink)), ..Default::default() } }
    pub fn fail(text: impl Into<String>) -> Done { Done { flash: Some((text.into(), Ink::Red)), ok: false, ..Default::default() } }
    pub fn and(mut self, t: Then) -> Done { self.then.push(t); self }
}
/// Run one job to its end. Errors are said in red, as the board says every error.
/// Words that did not go out are never lost: the board puts them back.
pub fn run(job: Job) -> Done {
    let unsent = match &job {
        Job::Tell { id, text, .. } => Some((text.clone(), id.clone())),
        Job::Add { text, .. } | Job::Ask { text, .. } => Some((text.clone(), String::new())),
        Job::Describe { id, text } => Some((text.clone(), id.clone())),
        _ => None,
    };
    let (about, kind) = (job.about(), job.kind());
    let mut d = run_one(job);
    d.about = about; d.kind = kind; d.seen = super::data::reads_started();
    if !d.ok { if let Some((text, to)) = unsent { d.then.push(Then::Unsent { text, to }); } }
    d
}
/// A setting the settings page changed: yours (or your entry for a repo), an automation's or a task's. None puts it back
/// to what it would be without this place's own answer. The value is typed text: JSON where it reads as JSON.
fn set_setting(id: &str, name: &str, value: Option<String>, whose: &Whose) -> crate::err::Res<Done> {
    let value = value.map(|t| serde_json::from_str::<Value>(&t).unwrap_or_else(|_| json!(t)));
    match whose {
        Whose::You => write_yours(name, value.as_ref(), "")?,
        Whose::Repo(repo) => write_yours(name, value.as_ref(), repo)?,
        Whose::Auto => match &value {
            Some(v) => { crate::automations::list::set_setting(id, name, v)?; }
            None => { crate::automations::list::unset_setting(id, name)?; }
        },
        Whose::Task => {
            let t = crate::store::tasks::find(id)?;
            let scope = Scope::task(&t);
            match &value { Some(v) => { set_value(name, v, &scope)?; } None => { unset_value(name, &scope)?; } }
        }
    }
    Ok(Done::default())
}
fn run_one(job: Job) -> Done {
    let green = |m: String| Done::say(m, Ink::Green);
    let out = (|| -> crate::err::Res<Done> {
        Ok(match job {
            Job::Tell { id, text, fresh } => {
                let out = talk::reply(&id, &text, crate::status_words::who::YOU)?;
                let ink = if out.msg.starts_with("queued") { Ink::Yellow } else { Ink::Green };
                let mut d = Done::say(out.msg.clone(), ink);
                if !fresh && out.msg == "Sent to the agent" { d.flash = Some((out.msg, Ink::Plain)); } // plainly sent: the box shows your words (said only with the chat hidden)
                d
            }
            Job::Delegate { id, name, now } => {
                let t = start::delegate_with(&id, vec![], crate::after::Wait { now, ..Default::default() })?;
                green(if let Some(w) = crate::after::waiting_words(&t) { format!("{name} {w}.") } else if t.s("stage") == "attempts" { format!("{} attempts are on {name}.", t.arr("attempts").len()) } else if t.s("stage") == "queued" { format!("{name} is {}.", crate::shown::queue::words(&t)) } else { format!("An agent is on {name}.") })
            }
            Job::Approve { id, seen, anyway } => green(finish_line::approve(&id, seen, anyway)?.msg),
            Job::FinishAnyway { id } => green(finish_line::finish_anyway(&id)?.msg),
            Job::Retry { id } => green(finish_line::retry(&id)?.msg),
            Job::CarryOn { id } => green(limits::carry_on(&id, false)?.msg),
            Job::SendFailure { id } => green(finish_line::send_failure(&id)?.msg),
            Job::SendError { id } => green(finish_line::send_error(&id)?.msg),
            Job::SendReview { id } => green(finish_line::send_review(&id)?.msg),
            Job::Stop { id, said } => { let s = talk::stop(&id)?; Done::say(talk::stopped(&said, &s.msg), Ink::Yellow) }
            Job::Pin { id, name, key } => { let t = filing::pin(&id)?; Done::say(if t.b("pinned") { format!("Pinned {name}. {key} unpins it.") } else { format!("Unpinned {name}.") }, Ink::Muted) }
            Job::PinPlace { repo, on } => Done::say(crate::actions::pins::pin_here(&repo, on)?.1, Ink::Muted),
            Job::Archive { id, said } => { archive::archive(&id)?; Done::say(said, Ink::Green).and(Then::Archived(id)) }
            Job::Restore { id, said } => { archive::restore(&id)?; Done::say(said, Ink::Green).and(Then::Left(id)) }
            Job::Clear { id, name } => {
                let (_, kept, ends) = archive::clear(&id)?;
                let first = if kept.is_empty() { format!("Removed {name}.") } else { format!("Removed {name}. Kept, so no work is lost: {}", kept.join(", ")) };
                Done::say(crate::leftovers::then_say(&first, &ends.said()), if kept.is_empty() && ends.left.is_empty() { Ink::Muted } else { Ink::Yellow })
            }
            Job::Pick { id, letter } => green(crate::attempts::settle::pick(&id, &letter)?.msg),
            Job::Add { cwd, text, delegate } => {
                let (title, rest) = text.split_once('\n').unwrap_or((&text, ""));
                let t = filing::add(std::path::Path::new(&cwd), title, filing::AddOpts { description: rest.into(), ..Default::default() })?;
                if delegate { start::delegate(t.s("id"), vec![])?; }
                green(format!("{}: added{}", t.s("id"), if delegate { ", an agent is on it" } else { "" })).and(Then::Sel(t.t("id")))
            }
            Job::Ask { to, cwd, text, delegate, about } => {
                let co = crate::coordinator::co::Co::of(&crate::tern::cli::current_session(), &to);
                crate::coordinator::requests::send(std::path::Path::new(&cwd), &text, delegate, &about, &co)?;
                Done::say(format!("Sent to the {}.", co.name()), Ink::Plain)
            }
            Job::OpenCoordinator { to } => {
                let co = crate::coordinator::co::Co::of(&crate::tern::cli::current_session(), &to);
                crate::coordinator::look::go_in(&co, 30000)?;
                Done::default()
            }
            Job::Describe { id, text } => {
                let t = crate::store::tasks::find(&id)?;
                let desc = if t.b("description") { format!("{}\n\n{text}", t.s("description")) } else { text };
                filing::describe(&id, &desc)?;
                green(format!("{id}: updated (description)"))
            }
            Job::AutoTurn { id, on } => { let (w, ink) = crate::automations::show::turned_words(&crate::automations::list::turn(&id, on)?); Done::say(w, ink) }
            Job::AutoFire { id } => { let a = crate::automations::list::find(&id)?; let f = crate::automations::fire::fire(&id, crate::automations::told::Cause::Run, crate::clock::now())?; let (w, ink) = crate::automations::show::fired_words(&a, &f); Done::say(w, ink) }
            Job::AutoRemove { id, name } => { crate::automations::list::remove(&id)?; Done::say(format!("Removed the automation \"{name}\"."), Ink::Muted).and(Then::AutoGone) }
            Job::Set { id, name, value, whose } => set_setting(&id, &name, value, &whose)?,
            Job::ChatLeft { id } => { crate::finish::chat::left(&id); Done::default() }
            Job::OpenLink { link, what } => match crate::opener::open(&link) {
                Ok(()) => Done::default(),
                Err(why) => Done::say(format!("Nothing opens its {what} here ({why}): copied the link instead. {link}"), Ink::Yellow).and(Then::Copy(link)),
            },
            Job::FreeSize { pids } => {
                let ended = pids.iter().filter(|p| crate::sys::send_signal(**p, crate::sys::TERM_SIGNAL)).count();
                if ended > 0 { Done::say(format!("Ended {}. The board has its own size again in a moment.", if ended == 1 { "the remote view of this pane".to_string() } else { format!("{ended} remote views of this pane") }), Ink::Green) }
                else { Done::say("The remote view could not be ended from here: close it where it runs.", Ink::Yellow) }
            }
            Job::OpenAgent { id } => {
                let t = crate::store::tasks::find(&id)?;
                let pane = t.at("link").t("pane");
                if pane.is_empty() { return Ok(Done::fail("This task has no agent to go into.")); }
                crate::flow::task::h(&t).agent_focus(&pane)?;
                Done::default().and(Then::Opened(id))
            }
            Job::Nothing => Done::default(),
        })
    })();
    out.unwrap_or_else(|e| Done::fail(e.msg))
}
