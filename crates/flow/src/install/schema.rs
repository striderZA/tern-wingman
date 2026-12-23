//! The data schema of the home folder (`install.json`: schema number and the program version that last installed). The
//! program carries the number it writes. A program newer than the data's schema first makes a dated backup of the board's
//! data and settings (`backups/<time>-schema<N>/`, N the schema it keeps); an older program meeting newer data (a rollback)
//! restores the newest backup of its own schema, after saving the newer data the same way, and refuses when it has none.
use super::layout::{backups_dir, state_file};
use crate::err::Res;
use crate::fail;
use crate::json::*;
use crate::store::files::{config_dir, data_dir, read_obj, write_json};
use std::path::{Path, PathBuf};

/// The schema this program reads and writes.
pub const SCHEMA: u32 = 1;
/// What `prepare` did, for the words said to the person.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome { Fresh, Same, Backed(PathBuf), Restored(PathBuf) }

pub fn stored() -> Option<u32> { read_obj(&state_file()).map(|o| o.i("schema") as u32).filter(|n| *n > 0) }
pub fn write(schema: u32, version: &str) -> Res<()> { write_json(&state_file(), &json!({ "schema": schema, "version": version })) }
/// The two folders a backup holds: the board's data and its settings (where they are, which a variable can move).
fn parts() -> [(&'static str, PathBuf); 2] { [("data", data_dir()), ("settings", config_dir())] }
fn stamp(tag: &str) -> PathBuf {
    let t = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let mut n = 0;
    loop {
        let p = backups_dir().join(format!("{t}{}-{tag}", if n == 0 { String::new() } else { format!("-{n}") }));
        if !p.exists() { return p; }
        n += 1;
    }
}
fn save(tag: &str) -> Res<PathBuf> {
    let dir = stamp(tag);
    for (name, from) in parts() { if from.is_dir() { crate::util::copy_dir(&from, &dir.join(name))?; } }
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}
/// The newest backup made at this schema.
fn newest(schema: u32) -> Option<PathBuf> {
    let tail = format!("-schema{schema}");
    let mut found: Vec<PathBuf> = std::fs::read_dir(backups_dir()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n.to_string_lossy().ends_with(&tail))).collect();
    found.sort();
    found.pop()
}
fn replace(to: &Path, from: &Path) -> Res<()> {
    if to.exists() { std::fs::remove_dir_all(to)?; }
    if from.is_dir() { crate::util::copy_dir(from, to)?; }
    Ok(())
}
/// Brings the home's data to this program's schema (`program`), backing up or restoring as above. Nothing is changed when it fails.
pub fn prepare(program: u32, version: &str) -> Res<Outcome> {
    let out = match stored() {
        None => Outcome::Fresh,
        Some(s) if s == program => Outcome::Same,
        Some(s) if s < program => Outcome::Backed(save(&format!("schema{s}"))?),
        Some(s) => {
            let Some(from) = newest(program) else { fail!("The data in {} is schema {s}, newer than the schema {program} this tern-wingman {version} reads, and no backup of schema {program} is kept in {}: run the newer tern-wingman again, or remove the data by hand.", super::layout::home().display(), backups_dir().display()) };
            save(&format!("schema{s}"))?;
            for (name, to) in parts() { replace(&to, &from.join(name))?; }
            Outcome::Restored(from)
        }
    };
    write(program, version)?;
    Ok(out)
}
