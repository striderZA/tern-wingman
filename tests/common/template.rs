//! The Git repos of the tests, copied from templates. A template is built once per kind of repo (with an origin or not,
//! and with the repo settings committed in its first commit), by git. Every world copies it and owns the copy: its own
//! folders, objects and remote, so nothing a test does reaches the template or another world. A copy is the repo a
//! fresh `git init` and commit would give that world: the same commit, branch, upstream and remote, with no git call.
use std::path::{Path, PathBuf};
use tw_flow::json::Value;
use super::worktrees::git;
use super::ORIGIN_URL;

/// The template folder for this kind of repo, built when it is not there yet. It lives in the test target's temporary
/// folder (`CARGO_TARGET_TMPDIR`), so `cargo clean` removes it and a later run reuses it. The folder's name holds a hash
/// of this file and of mod.rs (where the world's git environment and the recipe's callers live) and of the repo settings,
/// so a template built by an older recipe or for other settings is never copied.
pub fn of(origin: bool, repo_settings: Option<&Value>) -> PathBuf {
    let settings = repo_settings.map(|v| v.to_string()).unwrap_or_default();
    let kind = if origin { "origin" } else { "plain" };
    let recipe = fnv1a(&[include_bytes!("template.rs").as_slice(), include_bytes!("mod.rs")].concat());
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("git-templates").join(format!("{kind}-{recipe:016x}-{:016x}", fnv1a(settings.as_bytes())));
    if !dir.is_dir() { build(&dir, origin, repo_settings); }
    dir
}

/// Copies the template's repo into `base`: the clone at `base/proj` and, with an origin, the bare repo at `base/origin.git`.
pub fn copy_into(template: &Path, base: &Path, origin: bool) {
    copy_dir(&template.join("proj"), &base.join("proj"));
    if origin { copy_dir(&template.join("origin.git"), &base.join("origin.git")); }
}

/// Builds the template under a folder of its own name plus this process's id, then renames it into place: a template
/// is complete or absent. Two processes building the same one race on the rename; the one that loses keeps the other's.
fn build(dir: &Path, origin: bool, repo_settings: Option<&Value>) {
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    let parent = dir.parent().unwrap();
    std::fs::create_dir_all(parent).unwrap();
    let building = parent.join(format!("{name}.building-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&building);
    let proj = building.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    git(&proj, &["init", "-q", "-b", "main"]);
    std::fs::write(proj.join("a.txt"), "one\n").unwrap();
    if let Some(rs) = repo_settings { std::fs::write(proj.join(".tern-wingman.json"), rs.to_string()).unwrap(); }
    git(&proj, &["add", "-A"]);
    git(&proj, &["commit", "-qm", "init"]);
    if origin {
        // Pushed by path, then the URL is put back to the GitHub one: the copies reach their own bare repo by `insteadOf`.
        let bare = building.join("origin.git").display().to_string();
        git(&building, &["init", "-q", "--bare", "-b", "main", &bare]);
        git(&proj, &["remote", "add", "origin", &bare]);
        git(&proj, &["push", "-q", "-u", "origin", "main"]);
        git(&proj, &["remote", "set-url", "origin", ORIGIN_URL]);
    }
    if std::fs::rename(&building, dir).is_err() {
        assert!(dir.is_dir(), "template {} could not be put in place", dir.display());
        let _ = std::fs::remove_dir_all(&building);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dst = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() { copy_dir(&e.path(), &dst) } else { std::fs::copy(e.path(), &dst).unwrap(); }
    }
}

/// FNV-1a: a cache key that stays the same across toolchains (the std hasher's output is not promised to).
fn fnv1a(bytes: &[u8]) -> u64 { bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3)) }
