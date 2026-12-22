//! The commands an agent (or a person at a shell) gives the board: tasks, settings, automations and the coordinators.
//! `serve`, `exec`, `turn-ended`, `run` and `plugin write` are in main.rs; everything else comes here (cli/tasks.rs).
pub mod flags;
pub mod help;
pub mod pins;
pub mod tasks;

use flags::{parse, refuse_unknown, Args};
use tw_flow::err::Res;
use tw_flow::json::*;
use tw_flow::store::{keys::{repo_keys, say_ids}, tasks::find};
use std::path::PathBuf;

/// Where the command runs: the current folder.
pub fn context_folder() -> PathBuf { std::env::current_dir().unwrap_or_else(|_| tw_flow::store::files::user_home()) }
/// Is the caller the agent of a task? A task's agent runs with the task's id in its environment (core/temp.rs); a
/// coordinator's agent does not, and belongs to no task.
pub fn caller() -> Option<(Obj, &'static str)> {
    if tw_flow::coordinator::requests::env_co().is_some() { return None; }
    let id = tw_flow::util::env_val("TERN_WINGMAN_ID")?;
    find(&id).ok().map(|t| (t, "agent"))
}

pub fn main(argv: Vec<String>) -> i32 {
    let a = parse(&argv);
    let cmd = a.pos.first().cloned().unwrap_or_else(|| "help".into());
    match run(&cmd, &a) {
        Ok(code) => code,
        Err(e) => { eprintln!("{}", say_ids(&e.msg, &repo_keys())); 1 }
    }
}
fn run(cmd: &str, a: &Args) -> Res<i32> {
    // A flag the command does not know is refused before anything is done, with the nearest right one named.
    refuse_unknown(cmd, a)?;
    match cmd {
        "help" => { print!("{}", help::HELP); return Ok(0); }
        _ if a.flags.b("help") => { print!("{}", help::HELP); return Ok(0); }
        "doctor" => return Ok(tw_flow::doctor::doctor_main(crate::PLUGIN_FILES)),
        "version" => { println!("tern-wingman {} ({})", tw_flow::store::files::VERSION, tw_flow::store::files::bin().display()); return Ok(0); }
        _ => {}
    }
    let (value, said) = tasks::command(cmd, a)?;
    // What a person reads names a task by its repo's short key where it has one (`HSW-134: updated`); --json keeps ids.
    if a.flags.b("json") { println!("{}", serde_json::to_string_pretty(&value).unwrap_or_default()); }
    else { println!("{}", if said.is_empty() { serde_json::to_string_pretty(&value).unwrap_or_default() } else { say_ids(&said, &repo_keys()) }); }
    Ok(0)
}
