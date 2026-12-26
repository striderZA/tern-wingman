//! The Git repos of the tests, copied from templates. A template is built once per kind of repo (with an origin or not,
//! and with the repo settings committed in its first commit), by git. Every world copies it and owns the copy: its own
//! folders, objects and remote, so nothing a test does reaches the template or another world. A copy is the repo a
//! fresh `git init` and commit would give that world: the same commit, branch, upstream and remote, with no git call.
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use tw_flow::json::Value;
use super::{git, ORIGIN_URL};

/// The template folder for this kind of repo, built when it is not there yet. It lives in the test target's temporary
/// folder (`CARGO_TARGET_TMPDIR`), so `cargo clean` removes it and a later run reuses it. Its name holds a hash of the
/// recipe (this file, mod.rs, origin.rs, worktrees.rs and the git program that runs) and of the repo settings, so a
/// template built by another recipe, another git, or for other settings is never copied.
pub fn of(origin: bool, repo_settings: Option<&Value>) -> PathBuf {
    static RECIPE: LazyLock<u64> = LazyLock::new(|| fnv1a(&[
        include_bytes!("template.rs").as_slice(), include_bytes!("mod.rs"), include_bytes!("origin.rs"), include_bytes!("worktrees.rs"),
        git_identity().as_bytes(),
    ].concat()));
    let recipe = *RECIPE;
    let settings = repo_settings.map(|v| v.to_string()).unwrap_or_default();
    let kind = if origin { "origin" } else { "plain" };
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("git-templates").join(format!("{kind}-{recipe:016x}-{:016x}", fnv1a(settings.as_bytes())));
    if !dir.is_dir() { build(&dir, origin, repo_settings); }
    dir
}

/// Copies the template's repo into `base`: the clone at `base/proj` and, with an origin, the bare repo at `base/origin.git`.
pub fn copy_into(template: &Path, base: &Path, origin: bool) {
    copy_dir(&template.join("proj"), &base.join("proj"));
    if origin { copy_dir(&template.join("origin.git"), &base.join("origin.git")); }
}

/// Builds the template under a folder of its own name plus this process's id, then renames it into place: a template is
/// complete or absent. Every git step panics on failure (`super::git`), so a failed build never reaches the rename; the
/// guard removes the partial folder on the way out. Two processes building the same template race on the rename; the one
/// that loses keeps the other's.
fn build(dir: &Path, origin: bool, repo_settings: Option<&Value>) {
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    let parent = dir.parent().unwrap();
    std::fs::create_dir_all(parent).unwrap();
    let building = Partial(parent.join(format!("{name}.building-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&building.0);
    let proj = building.0.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    git(&proj, &["init", "-q", "-b", "main"]);
    std::fs::write(proj.join("a.txt"), "one\n").unwrap();
    if let Some(rs) = repo_settings { std::fs::write(proj.join(".tern-wingman.json"), rs.to_string()).unwrap(); }
    git(&proj, &["add", "-A"]);
    git(&proj, &["commit", "-qm", "init"]);
    git(&proj, &["rev-parse", "--verify", "-q", "HEAD"]);
    if origin {
        // Pushed by path, then the URL is put back to the GitHub one: the copies reach their own bare repo by `insteadOf`.
        let bare = building.0.join("origin.git").display().to_string();
        git(&building.0, &["init", "-q", "--bare", "-b", "main", &bare]);
        git(&proj, &["remote", "add", "origin", &bare]);
        git(&proj, &["push", "-q", "-u", "origin", "main"]);
        git(&proj, &["remote", "set-url", "origin", ORIGIN_URL]);
        git(&building.0.join("origin.git"), &["rev-parse", "--verify", "-q", "refs/heads/main"]);
    }
    if std::fs::rename(&building.0, dir).is_err() {
        assert!(dir.is_dir(), "template {} could not be put in place", dir.display());
    }
}

/// A folder that is removed when it goes out of scope (a failed build); a renamed one is no longer at its path.
struct Partial(PathBuf);
impl Drop for Partial {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dst = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() { copy_dir(&e.path(), &dst) } else { std::fs::copy(e.path(), &dst).unwrap(); }
    }
}

/// The git program on PATH, identified by its path, size and modification time: found without starting it, so the
/// key costs no process. A different git (or a different build of it) builds a different template.
fn git_identity() -> String {
    let (names, sep) = if cfg!(windows) { (&["git.exe", "git"][..], ';') } else { (&["git"][..], ':') };
    for dir in std::env::var("PATH").unwrap_or_default().split(sep) {
        for n in names {
            let p = Path::new(dir).join(n);
            if let Ok(m) = std::fs::metadata(&p) {
                if m.is_file() {
                    let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                    return format!("{}:{}:{t}", p.display(), m.len());
                }
            }
        }
    }
    "no git on PATH".into()
}

/// FNV-1a: a cache key that stays the same across toolchains (the std hasher's output is not promised to).
fn fnv1a(bytes: &[u8]) -> u64 { bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3)) }
