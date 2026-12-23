//! `tern-wingman install`, `update` and `uninstall` (HW-1 §7.3). Everything is in the home folder except the plugin's link in
//! Tern and the how-to skill in omp's skills folder.
//!
//! - `install`: keeps this program as `bin/<version>/`, writes the matching plugin package to `plugin/<version>/`, brings the
//!   data to this program's schema (backup or restore, schema.rs), links the package in Tern (`tern plugin link`), writes the skill.
//! - `update [--to VERSION] [--archive FILE]`: gets the release (fetch.rs), keeps it in `bin/<version>/` and runs *its* `install`, so
//!   binary and plugin always match. A version already kept is not fetched: `--to <older>` is the rollback. When the new
//!   version's install fails, the version that was installed is installed again.
//! - `uninstall`: unlinks the plugin, removes the skill, and after a prompt the home folder.
//!
//! None of them reads or writes herdr-wingman's home, launcher, configuration or plugin.
pub mod fetch;
pub mod layout;
pub mod schema;
pub mod skill;

use crate::err::Res;
use crate::fail;
use crate::store::files::{bin, VERSION};
use layout::*;
use std::path::{Path, PathBuf};

/// Flags the three commands take.
#[derive(Default, Debug)]
pub struct Opts { pub window: Option<String>, pub link: bool, pub to: Option<String>, pub archive: Option<PathBuf>, pub sha256: Option<String>, pub repo: Option<String>, pub yes: bool }
pub fn parse(a: &[String]) -> Res<Opts> {
    let mut o = Opts { link: true, ..Default::default() };
    let mut it = a.iter();
    while let Some(f) = it.next() {
        let mut val = |n: &str| it.next().cloned().ok_or_else(|| crate::err::Error::refused(format!("{n} needs a value")));
        match f.as_str() {
            "--window" => o.window = Some(val("--window")?),
            "--to" => o.to = Some(val("--to")?),
            "--archive" => o.archive = Some(PathBuf::from(val("--archive")?)),
            "--sha256" => o.sha256 = Some(val("--sha256")?),
            "--repo" => o.repo = Some(val("--repo")?),
            "--no-link" => o.link = false,
            "--yes" | "-y" => o.yes = true,
            other => fail!("unknown option {other}"),
        }
    }
    Ok(o)
}
/// Whether the home is another installation's (never touched).
fn refuse_foreign() -> Res<()> {
    let h = home();
    if crate::doctor::home::is_herdr_wingman(&h) { fail!("The home folder {} is herdr-wingman's: Tern Wingman keeps its own state apart from it (TERN_WINGMAN_HOME names another)", h.display()); }
    Ok(())
}
/// The plugin package for the program at `binary`: its files, `home.txt` (the board's home) and `binary.txt` (the program the host half starts).
pub fn write_package(dir: &Path, files: &[(&str, &str)], binary: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, text) in files { std::fs::write(dir.join(name), text)?; }
    std::fs::write(dir.join("home.txt"), home().display().to_string())?;
    std::fs::write(dir.join("binary.txt"), binary.display().to_string())
}
/// This program kept as `bin/<version>/` (with the licence and notices that came with it); the kept path.
fn keep_self() -> Res<PathBuf> {
    let (me, dest) = (bin(), exe(VERSION));
    let same = |a: &Path, b: &Path| matches!((crate::sys::canonicalize(a), crate::sys::canonicalize(b)), (Ok(x), Ok(y)) if x == y);
    if same(&me, &dest) { return Ok(dest); }
    std::fs::create_dir_all(bin_dir(VERSION))?;
    if dest.is_file() && fetch::sha256(&dest)? == fetch::sha256(&me)? { return Ok(dest); }
    let tmp = dest.with_extension("new");
    std::fs::copy(&me, &tmp)?;
    if let Err(e) = crate::sys::replace_file(&tmp, &dest) { let _ = std::fs::remove_file(&tmp); fail!("{} could not be replaced ({e}): is that version running?", dest.display()); }
    if let Some(from) = me.parent() { for n in ["LICENSE", "THIRD-PARTY-NOTICES", "README.md"] { let _ = std::fs::copy(from.join(n), bin_dir(VERSION).join(n)); } }
    Ok(dest)
}
fn link(dir: &Path, o: &Opts) -> Res<String> {
    let mut a = vec!["plugin".to_string(), "link".into(), dir.display().to_string()];
    if let Some(w) = &o.window { a.extend(["--window".into(), w.clone()]); }
    if !o.link { return Ok(format!("Not linked (--no-link). Run: tern {}", a.join(" "))); }
    crate::tern::fallback::run(&a).map_err(|e| crate::err::Error::new(format!("{}; the files are in place, link them with: tern {}", e.message, a.join(" "))))?;
    Ok(format!("Linked the plugin from {}", dir.display()))
}
/// Installs this program; the lines to say.
pub fn install(files: &[(&str, &str)], o: &Opts) -> Res<Vec<String>> {
    refuse_foreign()?;
    let mut say = vec![];
    std::fs::create_dir_all(home())?;
    match schema::prepare(schema::SCHEMA, VERSION)? {
        schema::Outcome::Backed(d) => say.push(format!("Data backed up to {} before moving to schema {}", d.display(), schema::SCHEMA)),
        schema::Outcome::Restored(d) => say.push(format!("Data restored from {} (schema {}); the newer data was saved in backups/", d.display(), schema::SCHEMA)),
        _ => {}
    }
    let program = keep_self()?;
    say.push(format!("tern-wingman {VERSION} kept as {}", program.display()));
    let pkg = plugin_dir(VERSION);
    write_package(&pkg, files, &program)?;
    say.push(link(&pkg, o)?);
    if let Err(e) = skill::write() { say.push(format!("The how-to skill could not be written: {e}")); } else { say.push(format!("Skill written to {}", skill::file().display())); }
    Ok(say)
}
/// The version installed last (the home's own record), else this program's.
fn installed() -> String { use crate::json::*; crate::store::files::read_obj(&state_file()).map(|o| o.t("version")).filter(|v| !v.is_empty()).unwrap_or_else(|| VERSION.to_string()) }
fn run_install(exe: &Path, o: &Opts) -> bool {
    let mut c = std::process::Command::new(exe);
    c.arg("install");
    if let Some(w) = &o.window { c.args(["--window", w]); }
    if !o.link { c.arg("--no-link"); }
    c.status().is_ok_and(|s| s.success())
}
/// Keeps a release's unpacked files as `bin/<version>/`.
fn keep_unpacked(exe_in: &Path, version: &str) -> Res<()> {
    let from = exe_in.parent().unwrap_or(Path::new("."));
    // The same program already kept (it may be running: Windows cannot replace it) stays as it is.
    if exe(version).is_file() && fetch::sha256(&exe(version))? == fetch::sha256(exe_in)? { return Ok(()); }
    if bin_dir(version).exists() { std::fs::remove_dir_all(bin_dir(version))?; }
    crate::util::copy_dir(from, &bin_dir(version))?;
    Ok(())
}
/// Gets the target version where `bin/` can have it: from `--archive`, or from the repo's release.
fn acquire(o: &Opts, target: Option<&str>) -> Res<String> {
    let tmp = std::env::temp_dir().join(format!("tern-wingman-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let res = (|| -> Res<String> {
        let (archive, want) = match (&o.archive, target) {
            (Some(f), _) => {
                let Some(hex) = o.sha256.clone().or_else(|| std::fs::read_to_string(format!("{}.sha256", f.display())).ok().and_then(|t| t.split_whitespace().next().map(String::from))) else { fail!("--archive needs its checksum: --sha256 HEX, or a file {}.sha256", f.display()) };
                fetch::verify(f, &hex)?;
                (f.clone(), target.map(String::from))
            }
            (None, Some(v)) => (fetch::download(o.repo.as_deref().unwrap_or(fetch::REPO), v, &tmp)?, Some(v.to_string())),
            (None, None) => fail!("no version to fetch"),
        };
        let out = tmp.join("unpacked");
        fetch::unpack(&archive, &out)?;
        let Some(exe) = fetch::find_exe(&out) else { fail!("{} holds no {}", archive.display(), exe_name()) };
        let Some(got) = fetch::version_of(&exe) else { fail!("the program in {} does not say its version", archive.display()) };
        if want.as_deref().is_some_and(|w| w != got) { fail!("the release holds tern-wingman {got}, not {}: it is not kept", want.unwrap_or_default()); }
        if version_ok(&got).as_deref() != Some(got.as_str()) { fail!("the version {got} is not usable") }
        keep_unpacked(&exe, &got)?;
        Ok(got)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    res
}
/// Updates to the latest release, or to `--to`; a version already kept is switched to without fetching (a rollback).
pub fn update(o: &Opts) -> Res<Vec<String>> {
    refuse_foreign()?;
    let was = installed();
    let wanted = match &o.to { Some(t) => Some(version_ok(t).ok_or_else(|| crate::err::Error::refused(format!("{t} is not a version")))?), None => None };
    let mut say = vec![];
    let target = match (&o.archive, wanted) {
        (Some(_), w) => acquire(o, w.as_deref())?,
        (None, Some(w)) if exe(&w).is_file() => w,
        (None, Some(w)) => acquire(o, Some(&w))?,
        (None, None) => {
            let v = fetch::latest(o.repo.as_deref().unwrap_or(fetch::REPO))?;
            if !crate::util::newer(&v, &was) { return Ok(vec![format!("tern-wingman {was} is the latest ({v})")]); }
            acquire(o, Some(&v))?
        }
    };
    say.push(format!("tern-wingman {target} is kept in {}", bin_dir(&target).display()));
    if run_install(&exe(&target), o) {
        say.push(format!("{} tern-wingman {was} → {target}", if crate::util::newer(&was, &target) { "Rolled back" } else { "Updated" }));
        return Ok(say);
    }
    if target != was && exe(&was).is_file() && run_install(&exe(&was), o) { fail!("tern-wingman {target} could not be installed; {was} is installed again"); }
    fail!("tern-wingman {target} could not be installed")
}
/// Everything under `dir` removed that can be (the running program cannot be, on Windows); what could not be goes in `left`.
fn remove_all(dir: &Path, left: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let t = match e.file_type() { Ok(t) => t, Err(_) => { left.push(p); continue; } };
        // A link (symlink, or a Windows junction) is removed itself, never followed: it may point out of the home.
        if t.is_symlink() { if std::fs::remove_file(&p).is_err() && std::fs::remove_dir(&p).is_err() { left.push(p); } }
        else if t.is_dir() { remove_all(&p, left); let _ = std::fs::remove_dir(&p); }
        else if std::fs::remove_file(&p).is_err() { left.push(p); }
    }
}
/// Unlinks the plugin and removes the skill, and the home when `confirm` says so; the lines to say.
pub fn uninstall(o: &Opts, confirm: impl FnOnce(&Path) -> bool) -> Res<Vec<String>> {
    refuse_foreign()?;
    let h = home();
    if schema::stored().is_none() { fail!("{} is not an installed Tern Wingman home (it has no install.json): nothing is removed. Run tern-wingman install first, or remove the folder by hand.", h.display()); }
    let mut say = vec![];
    let mut a = vec!["plugin".to_string(), "unlink".into(), crate::doctor::plugin::ID.into()];
    if let Some(w) = &o.window { a.extend(["--window".into(), w.clone()]); }
    match crate::tern::fallback::run(&a) { Ok(_) => say.push("Plugin unlinked from Tern".into()), Err(e) => say.push(format!("The plugin was not unlinked ({}); run: tern {}", e.message, a.join(" "))) }
    if skill::remove() { say.push("Skill removed".into()); }
    if !(o.yes || confirm(&h)) { say.push(format!("{} kept", h.display())); return Ok(say); }
    let mut left = vec![];
    remove_all(&h, &mut left);
    if left.is_empty() { let _ = std::fs::remove_dir(&h); say.push(format!("{} removed", h.display())); }
    else { say.push(format!("{} removed except {} (in use): delete it by hand", h.display(), left.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", "))); }
    Ok(say)
}
/// The command line of the three: what main.rs calls.
pub fn main(cmd: &str, args: &[String], files: &[(&str, &str)]) -> i32 {
    let res = parse(args).and_then(|o| match cmd {
        "install" => install(files, &o),
        "update" => update(&o),
        _ => uninstall(&o, |h| {
            use std::io::Write;
            print!("Remove {} with all tasks, settings, reports and worktrees in it? [y/N] ", h.display());
            let _ = std::io::stdout().flush();
            let mut s = String::new();
            std::io::stdin().read_line(&mut s).is_ok() && matches!(s.trim().to_ascii_lowercase().as_str(), "y" | "yes")
        }),
    });
    match res { Ok(lines) => { for l in lines { println!("{l}"); } 0 } Err(e) => { eprintln!("tern-wingman {cmd}: {}", e.msg); 1 } }
}
