//! Where an installation keeps its parts, all inside the home folder (HW-1 §7.2): one folder of the program per version
//! (`bin/<version>/`), one plugin package per version (`plugin/<version>/`, which names that program), the data
//! schema's marker (`install.json`) and the dated backups made when the schema changes (`backups/`).
//! Nothing here is outside the home, and nothing is herdr-wingman's.
use crate::store::files::{absolute, home_dir};
use std::path::PathBuf;

pub fn home() -> PathBuf { absolute(&home_dir()) }
pub fn exe_name() -> &'static str { if cfg!(windows) { "tern-wingman.exe" } else { "tern-wingman" } }
pub fn bin_dir(version: &str) -> PathBuf { home().join("bin").join(version) }
pub fn exe(version: &str) -> PathBuf { bin_dir(version).join(exe_name()) }
pub fn plugin_dir(version: &str) -> PathBuf { home().join("plugin").join(version) }
pub fn state_file() -> PathBuf { home().join("install.json") }
pub fn backups_dir() -> PathBuf { home().join("backups") }
/// The versions whose program is kept (what `update --to` can go back to), oldest first.
pub fn kept() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(home().join("bin")).into_iter().flatten().flatten()
        .filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| exe(n).is_file()).collect();
    v.sort_by(|a, b| if crate::util::newer(a, b) { std::cmp::Ordering::Greater } else if crate::util::newer(b, a) { std::cmp::Ordering::Less } else { a.cmp(b) });
    v
}
/// A version as a release names it: `0.1.0` (a leading `v` is dropped); anything else is refused, so it is safe in a path.
pub fn version_ok(v: &str) -> Option<String> {
    let v = v.trim().trim_start_matches('v');
    (!v.is_empty() && v.chars().next().is_some_and(|c| c.is_ascii_digit()) && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '+')).then(|| v.to_string())
}
