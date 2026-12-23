//! Tern itself, for `doctor`: the command runs and is new enough, its daemon answers, and (on Windows) which of Tern's two
//! daemons this shell reaches. Tern keeps one daemon for normal processes and a separate one for elevated ones
//! (`\\.\pipe\tern-<user>` and `…-admin`); a `tern` command binds to the one of its own elevation, so a normal shell cannot
//! see an elevated window's session, and the other way round.
use super::Found;
use crate::json::*;
use crate::tern::fallback::run;
use std::path::PathBuf;

/// The oldest Tern the board works with: 1.0.1, the build every interaction was verified on (checked-on-tern.md). 0.9.60 is
/// too old: its window plugins have no `cx.hosts:send`, which the plugin's window half calls on every beat (seen on 0.9.60, 
/// release run), so the board would not work there. The plugin manifest is schema 1, TSP v1, which Tern does not promise to keep.
pub const MIN_TERN: &str = "1.0.1";

/// Who is asking and which daemons are there. `windows`: the platform has two daemons at all. `normal` / `admin`: whether
/// that daemon's pipe is there (None: not looked at on this platform).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Level { pub windows: bool, pub elevated: bool, pub normal: Option<bool>, pub admin: Option<bool> }
/// What Tern said. `version`: the number, or why the command did not run. `plugins`: its catalog, or why it gave none.
/// `sessions`: how many sessions its daemon keeps, or why it did not answer.
#[derive(Clone, Debug)]
pub struct Tern { pub version: Result<String, String>, pub plugins: Result<Vec<Value>, String>, pub sessions: Result<usize, String>, pub plugin_dir: Option<PathBuf>, pub level: Level }
impl Default for Tern { fn default() -> Self { Tern { version: Err("not asked".into()), plugins: Ok(vec![]), sessions: Ok(0), plugin_dir: None, level: Level::default() } } }

fn say(args: &[&str]) -> Result<String, String> { run(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>()).map_err(|e| e.message) }
/// The first dotted number in what `tern --version` printed (`tern 0.9.60 (ce4a63c)`).
pub fn version_in(text: &str) -> Option<String> {
    text.split_whitespace().map(|w| w.trim_start_matches('v')).find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit()) && w.contains('.')).map(String::from)
}
pub fn level_here() -> Level {
    let windows = cfg!(windows);
    let (normal, admin) = if windows {
        let user = std::env::var("USERNAME").unwrap_or_default();
        (Some(crate::sys::socket_exists(&format!("tern-{user}"))), Some(crate::sys::socket_exists(&format!("tern-{user}-admin"))))
    } else { (None, None) };
    Level { windows, elevated: crate::sys::elevated(), normal, admin }
}
/// Asked of Tern itself.
pub fn ask() -> Tern {
    let version = say(&["--version"]).and_then(|t| version_in(&t).ok_or_else(|| format!("it said: {}", t.trim())));
    let level = level_here();
    if version.is_err() { return Tern { version, plugins: Ok(vec![]), sessions: Err("Tern does not run".into()), plugin_dir: None, level }; }
    let plugins = say(&["plugin", "list", "--json"]).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string())).map(|j| j.arr("plugins").to_vec());
    let sessions = say(&["ls", "--json"]).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string())).map(|j| j.arr("sessions").len());
    let plugin_dir = say(&["plugin", "dir"]).ok().map(|t| PathBuf::from(t.trim())).filter(|p| !p.as_os_str().is_empty());
    Tern { version, plugins, sessions, plugin_dir, level }
}
fn which(elevated: bool) -> &'static str { if elevated { "elevated" } else { "normal" } }
pub fn check(t: &Tern) -> Vec<Found> {
    let v = match &t.version {
        Ok(v) => v,
        Err(why) => return vec![Found::bad(format!("Tern does not run from here: {why}"), format!("Install Tern {MIN_TERN} or newer, or put `tern` on your PATH (TERN_WINGMAN_TERN names another program)"))],
    };
    let mut out = vec![];
    if crate::util::newer(MIN_TERN, v) { out.push(Found::bad(format!("tern {v} is older than {MIN_TERN}, the oldest the board was checked on"), "Update Tern, then restart it: tern restart")); }
    else { out.push(Found::ok(format!("tern {v}"))); }
    out.extend(level(t));
    out
}
/// The daemon and, on Windows, the elevation of this shell against the daemons there.
fn level(t: &Tern) -> Vec<Found> {
    let l = &t.level;
    let mut out = vec![];
    match &t.sessions {
        Ok(n) => out.push(Found::ok(format!("Tern's daemon answers, with {n} session{}", if *n == 1 { "" } else { "s" }))),
        Err(why) => out.push(Found::bad(format!("Tern's daemon does not answer: {why}"), "Open a Tern window (it starts the daemon), or run: tern daemon --login")),
    }
    if !l.windows { return out; }
    let (mine, other) = if l.elevated { (l.admin, l.normal) } else { (l.normal, l.admin) };
    out.push(Found::ok(format!("This shell is {}: `tern` from it reaches Tern's {} daemon", which(l.elevated), which(l.elevated))));
    if mine == Some(false) && other == Some(true) {
        out.push(Found::bad(format!("Tern's {} daemon is not running, but its {} one is, and a window attached to it keeps the board", which(l.elevated), which(!l.elevated)),
            format!("Run this check, and every tern-wingman command, from {} shell: the board runs at the level of your Tern window's daemon", if l.elevated { "a normal" } else { "an elevated" })));
    }
    if l.normal == Some(true) && l.admin == Some(true) {
        out.push(Found::ok("A normal and an elevated Tern daemon both run: the board's home allows one serve, so a plugin loaded by both runs once, in the daemon that started first"));
    }
    out
}
