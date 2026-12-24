//! The model names a program lists itself (kinds.rs `models.list`, or its app-server for the account it is signed in
//! with: models/server.rs), asked of the program and kept for an hour in models.json, and read by the program's own
//! format; or why they could not be had.
use super::super::kinds::{kind, program, Read};
use crate::clock::now;
use crate::json::*;
use crate::store::files::*;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const KEPT: i64 = 3_600_000;
/// The version of the list readers. Bump it when a reader changes: an entry written by an older reader (a pi list of
/// "No/models" from before the header rule, say) is not kept, so the program is asked again.
const FORMAT: i64 = 2;
const RUN_MS: u64 = 10_000;
/// The names a program takes, and the ones it shows (codex hides some it still takes). `signin`: the sign-in they are
/// for, where the program said it ("ChatGPT sign-in (pro plan)"); `from`: the command that said them, "" for its list's.
#[derive(Clone, Debug, Default)]
pub struct Names { pub taken: Vec<String>, pub shown: Vec<String>, pub signin: String, pub from: String }

fn file() -> PathBuf { data_dir().join("models.json") }
/// Codex's config.toml: TERN_WINGMAN_CODEX_TOML names another (a test's), else `$CODEX_HOME/config.toml`, else ~/.codex.
fn codex_file() -> PathBuf {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty()).map(PathBuf::from);
    var("TERN_WINGMAN_CODEX_TOML").unwrap_or_else(|| var("CODEX_HOME").unwrap_or_else(|| user_home().join(".codex")).join("config.toml"))
}
/// The program is pointed at a provider of its own, whose names its list does not hold: its names are not checked.
pub fn own_provider(k: &str) -> bool {
    match k {
        "claude" => ["ANTHROPIC_BASE_URL", "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX", "CLAUDE_CODE_USE_FOUNDRY"].iter().any(|v| crate::util::env_set(v)),
        "codex" => std::fs::read_to_string(codex_file()).map(|t| t.split("\n[").next().unwrap_or("").lines().any(|l| {
            let l = l.trim();
            l.starts_with("model_provider") && l["model_provider".len()..].trim_start().starts_with('=') && !l.contains("\"openai\"")
        })).unwrap_or(false),
        _ => false,
    }
}
fn kept(v: &Value) -> Listing {
    if v.i("fmt") == FORMAT && v.at("taken").is_array() { return Listing::Names(Names { taken: strings(v.at("taken")), shown: strings(v.at("shown")), signin: v.t("signin"), from: v.t("from") }); }
    Listing::Unchecked
}
/// The names this program said last, however old, without asking it again: for words written while the board works
/// (a model refused at a turn's end), which never wait for a program.
pub fn kept_names(k: &str) -> Option<Names> {
    if own_provider(k) { return None; }
    match kept(read_obj(&file()).unwrap_or_default().at(k)) { Listing::Names(n) => Some(n), _ => None }
}
/// The names a program takes, as far as they can be had.
#[derive(Clone, Debug)]
pub enum Listing {
    Names(Names),
    /// Not to be checked: it has no list, it is pointed at a provider of its own, or it is not installed here.
    Unchecked,
    /// It is installed but its list could not be read: why.
    Failed(String),
}
/// The names this program lists. `fresh`: asked again unless the kept list is under a minute old (a name it lacks may
/// be one the program has just added). A list that could not be read is not kept: the next try asks again.
pub fn listed(k: &str, fresh: bool) -> Listing {
    let Some(a) = kind(k) else { return Listing::Unchecked };
    if a.models.list.is_empty() || own_provider(k) { return Listing::Unchecked; }
    let all = read_obj(&file()).unwrap_or_default();
    let had = all.at(k);
    let age = now() - had.i("at");
    if had.i("fmt") == FORMAT && had.at("taken").is_array() && age < KEPT && !(fresh && age >= 60_000) { return kept(had); }
    // The tests never run a real program: they write models.json themselves.
    if crate::util::env_set("TERN_WINGMAN_NO_MODEL_LIST") { return kept(had); }
    // Its app-server first: the names of the account it is signed in with. Its list command when that cannot be asked.
    let served = if a.models.server.is_empty() { Err(String::new()) } else { super::server::ask(program(k), a.models.server) };
    let names = match served {
        Ok(Some(n)) => n,
        Ok(None) => return Listing::Unchecked,
        Err(_) => match run(program(k), a.models.list) { Ok(Some(out)) => read(a.models.read, &out), Ok(None) => return Listing::Unchecked, Err(why) => return Listing::Failed(why) },
    };
    // A run that succeeded but listed nothing (pi signed out prints "No models available") says it cannot tell us the
    // names: not a failure, and not kept, so the next try asks again.
    let mut all = read_obj(&file()).unwrap_or_default();
    if names.taken.is_empty() { all.put(k, json!({ "at": now() })); let _ = write_json(&file(), &Value::Object(all)); return Listing::Unchecked; }
    all.put(k, json!({ "fmt": FORMAT, "at": now(), "taken": names.taken, "shown": names.shown, "signin": names.signin, "from": names.from }));
    let _ = write_json(&file(), &Value::Object(all));
    Listing::Names(names)
}
/// The program's own command that lists its models, as typed.
pub fn list_command(k: &str) -> String { std::iter::once(program(k)).chain(kind(k).map(|a| a.models.list).unwrap_or(&[]).iter().copied()).collect::<Vec<_>>().join(" ") }
/// The time a program's list is given. opencode sets up its own database on its first run (12 to 25 s on the machine it
/// was checked on): a list cut at 10 s fails on every try until someone runs it by hand, so it is given a minute.
fn budget(prog: &str) -> u64 { if prog == "opencode" { 60_000 } else { RUN_MS } }
/// What the program printed; None when it is not installed here; Err: why it gave nothing.
pub fn run(prog: &str, args: &[&str]) -> Result<Option<String>, String> {
    let cmd = std::iter::once(prog).chain(args.iter().copied()).collect::<Vec<_>>().join(" ");
    let ms = budget(prog);
    let child = match Command::new(prog).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("`{cmd}` could not be run: {e}")),
    };
    let r = crate::proc::wait_with_timeout(child, ms).map_err(|_| format!("`{cmd}` gave no answer within {} seconds", ms / 1000))?;
    if r.status == 0 { return Ok(Some(r.stdout)); }
    let said = r.stderr.lines().chain(r.stdout.lines()).map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect::<String>();
    Err(format!("`{cmd}` failed (exit {}){}", r.status, if said.is_empty() { String::new() } else { format!(": {said}") }))
}
fn one_word(s: &str) -> bool { !s.is_empty() && !s.chars().any(char::is_whitespace) }
/// A program's list, read by its format.
pub fn read(how: Read, out: &str) -> Names {
    let mut n = Names::default();
    let add = |taken: &str, shown: bool, n: &mut Names| { if !n.taken.iter().any(|x| x == taken) { n.taken.push(taken.to_string()); } if shown && !n.shown.iter().any(|x| x == taken) { n.shown.push(taken.to_string()); } };
    match how {
        Read::None => {}
        Read::Catalog => {
            let v: Value = serde_json::from_str(out).unwrap_or(Value::Null);
            for m in v.arr("models") { if one_word(m.s("slug")) { add(m.s("slug"), m.s("visibility") != "hide", &mut n); } }
        }
        Read::Table => {
            // Rows only after the `provider model` header: pi's "No models available. ..." text has no table, and its
            // words must not read as a provider and a model.
            let mut in_table = false;
            for l in out.lines() {
                let cols: Vec<&str> = l.split_whitespace().collect();
                if cols.len() >= 2 && cols[0] == "provider" && cols[1] == "model" { in_table = true; continue; }
                if !in_table || cols.len() < 2 { continue; }
                add(&format!("{}/{}", cols[0], cols[1]), true, &mut n);
                if !cols[1].contains('/') { add(cols[1], false, &mut n); } // without its provider, where that cannot be misread
            }
        }
        Read::Dashed => for l in out.lines() { if let Some((name, _)) = l.split_once(" - ") { if one_word(name.trim()) { add(name.trim(), true, &mut n); } } },
        Read::Lines => for l in out.lines().map(str::trim) { if one_word(l) && !l.starts_with('[') { add(l, true, &mut n); } },
    }
    n
}
