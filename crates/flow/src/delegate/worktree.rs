//! What a fresh worktree is given: a free branch name (`workspace.branch`) and the files it gets a copy of. Where it
//! starts is from.rs.
use crate::flow::task::RULE_DIR;
use crate::json::*;
use crate::store::keys::repo_keys;
use crate::err::Res;
use crate::store::files::home_dir;
use crate::store::repos::{git_out, git_slow};
use crate::store::settings::branch::{branch_of, git_takes};
use crate::store::settings::branch_kind;
use crate::store::settings::lookup::setting_text;
use crate::store::settings_list::entry_of;
use std::path::{Path, PathBuf};

pub fn slug_of(title: &str) -> String {
    let mut s = String::new();
    for c in title.to_lowercase().chars() { if c.is_ascii_lowercase() || c.is_ascii_digit() { s.push(c); } else if !s.ends_with('-') { s.push('-'); } }
    s.trim_matches('-').chars().take(30).collect()
}
/// Where a task's worktree goes: `<home>/worktrees/<repo>/<n>-<slug>`, the repo's folder name, then the task's number and
/// slug (an attempt's number carries its letter: `12a-…`).
pub fn worktree_dir(root: &Path, t: &Obj) -> PathBuf {
    let slug = slug_of(t.s("title"));
    let name = if slug.is_empty() { t.t("n") } else { format!("{}-{slug}", t.t("n")) };
    home_dir().join("worktrees").join(root.file_name().unwrap_or_default()).join(name)
}
/// Whether `dir` is a place the board makes worktrees: below `<home>/worktrees`, by its path alone (a `..` is never one).
/// The board adds and removes worktrees only there, so a task whose record names another folder (your own checkout, a
/// worktree of another tool) is never touched by a cleanup.
pub fn owned(dir: &Path) -> bool {
    use std::path::Component;
    let norm = |p: &Path| -> Option<Vec<String>> {
        crate::store::files::absolute(p).components().map(|c| match c { Component::ParentDir => None, c => Some(if cfg!(windows) { c.as_os_str().to_string_lossy().to_lowercase() } else { c.as_os_str().to_string_lossy().into_owned() }) }).collect()
    };
    match (norm(dir), norm(&home_dir().join("worktrees"))) { (Some(d), Some(base)) => d.len() > base.len() && d.starts_with(&base), _ => false }
}
fn refuse_unowned(dir: &Path) -> Res<()> { if owned(dir) { Ok(()) } else { crate::fail!("{} is not under {}: the board makes and removes worktrees only there", dir.display(), home_dir().join("worktrees").display()) } }
/// Adds a worktree at `dir` on a new `branch` made from the commit `base`, with git itself (it makes the folders above
/// `dir` too). `--no-track`: the branch gets no upstream in the repo's shared config; the push at the finish sets it.
pub fn add_worktree(root: &Path, dir: &Path, branch: &str, base: &str) -> Res<()> {
    refuse_unowned(dir)?;
    git_slow(root, &["worktree", "add", "--no-track", "-b", branch, &dir.display().to_string(), base], 120000)?;
    Ok(())
}
/// Attaches the task's worktree at `dir` (worktree_dir) on the existing `branch`, with git. A valid worktree already at
/// `dir` is reused as it is.
pub fn attach_worktree(root: &Path, dir: &Path, branch: &str) -> Res<()> {
    refuse_unowned(dir)?;
    if dir.exists() && git_out(dir, &["rev-parse", "--is-inside-work-tree"]).is_ok() { return Ok(()); }
    git_slow(root, &["worktree", "add", &dir.display().to_string(), branch], 120000)?;
    Ok(())
}
/// Removes the task's worktree at `dir` with git, then prunes git's record of it. A `dir` already gone is not an error.
/// Callers have checked it has no uncommitted work.
pub fn remove_worktree(root: &Path, dir: &Path) -> Res<()> {
    refuse_unowned(dir)?;
    if dir.exists() {
        if let Err(e) = git_slow(root, &["worktree", "remove", "--force", &dir.display().to_string()], 120000) {
            // On Windows a folder something still holds open (a closing terminal's last handle, a watcher) cannot be deleted
            // after git has emptied and unregistered it: that is removed, and only the empty folder is left to the system.
            git_out(root, &["worktree", "prune"])?;
            let empty = std::fs::read_dir(dir).map(|mut d| d.next().is_none()).unwrap_or(false);
            let listed = git_out(root, &["worktree", "list", "--porcelain"]).map(|l| l.lines().any(|x| x.strip_prefix("worktree ").is_some_and(|p| p.replace('\\', "/").trim_end_matches('/') == dir.display().to_string().replace('\\', "/").trim_end_matches('/')))).unwrap_or(true);
            if !(empty && !listed) { return Err(e); }
            let _ = std::fs::remove_dir(dir);
        }
    }
    git_out(root, &["worktree", "prune"])?;
    Ok(())
}
/// The task's branch, named by `workspace.branch` (store/settings/branch.rs), and free: a name taken locally or on
/// origin gets `-2`, `-3` after it. A name git would not take (a pattern saved before it was checked) is the built-in one's.
pub fn free_branch(root: &Path, t: &Obj) -> String {
    let slug = slug_of(t.s("title"));
    let kind = branch_kind::of(&t.s("title"));
    let key = repo_keys().get(t.s("repo")).cloned().unwrap_or_default();
    let named = |pattern: &str| branch_of(pattern, &t.t("n"), &slug, &key, kind);
    let mut stem = named(&setting_text("workspace.branch", Some(t)));
    if !git_takes(&stem) { stem = named(&text(&entry_of("workspace.branch").map(|e| e.builtin.clone()).unwrap_or_default())); }
    first_free(&stem, |b| branch_taken(root, b))
}
/// `stem`, or `stem-2`, `stem-3` ...: the first name `taken` does not say is in use.
pub fn first_free(stem: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut branch = stem.to_string();
    let mut i = 2;
    while taken(&branch) { branch = format!("{stem}-{i}"); i += 1; }
    branch
}
/// Whether `branch` is in use: a local branch of that name, or one on origin.
pub fn branch_taken(root: &Path, branch: &str) -> bool {
    ["refs/heads", "refs/remotes/origin"].iter().any(|r| git_out(root, &["show-ref", "--verify", "--quiet", &format!("{r}/{branch}")]).is_ok())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).current_dir(dir).status().unwrap().success();
        assert!(ok, "git {args:?}");
    }

    #[test]
    fn free_branch_counts_past_names_taken_locally_or_on_origin() {
        let dir = std::env::temp_dir().join(format!("tw-free-branch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"]);
        git(&dir, &["commit", "-q", "--allow-empty", "-m", "start"]);
        git(&dir, &["branch", "feat"]);
        git(&dir, &["update-ref", "refs/remotes/origin/feat-2", "HEAD"]);
        assert_eq!(first_free("feat", |b| branch_taken(&dir, b)), "feat-3");
        assert_eq!(first_free("other", |b| branch_taken(&dir, b)), "other");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
/// Keep the board's folder (the files sent with words) out of the repo's status, without touching a committed file.
/// The exclude file is shared by all of the repo's worktrees.
pub fn exclude_rule_dir(root: &Path) {
    let own = root.join(".git").join("info");
    let file = if own.exists() { own.join("exclude") } else { match git_out(root, &["rev-parse", "--git-path", "info/exclude"]) { Ok(p) => root.join(p), Err(_) => return } };
    let cur = std::fs::read_to_string(&file).unwrap_or_default();
    let missing: Vec<String> = [RULE_DIR].iter().map(|d| format!("{d}/\n")).filter(|r| !cur.lines().any(|l| l.trim() == r.trim_end())).collect();
    if missing.is_empty() { return; }
    if let Some(d) = file.parent() { let _ = std::fs::create_dir_all(d); }
    let add = format!("{}{}", if cur.ends_with('\n') || cur.is_empty() { "" } else { "\n" }, missing.concat());
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(&file).and_then(|mut f| std::io::Write::write_all(&mut f, add.as_bytes()));
}
fn glob_match(pattern: &str, s: &str) -> bool {
    let p = pattern.trim_start_matches('/').trim_end_matches('/');
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 { return s == p; }
    let mut rest = s;
    if !rest.starts_with(parts[0]) { return false; }
    rest = &rest[parts[0].len()..];
    for (i, part) in parts[1..].iter().enumerate() {
        if i == parts.len() - 2 { return rest.ends_with(part); }
        match rest.find(part) { Some(at) => rest = &rest[at + part.len()..], None => return false }
    }
    true
}
fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(from)?.is_dir() { std::fs::create_dir_all(to)?; for e in std::fs::read_dir(from)? { let e = e?; copy_all(&e.path(), &to.join(e.file_name()))?; } Ok(()) }
    else { if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; } std::fs::copy(from, to).map(|_| ()) }
}
/// Ignored files a fresh worktree lacks (.env and the like): copy those named by `include` and by .worktreeinclude.
pub fn copy_includes(root: &Path, dir: &Path, include: &[String]) {
    let mut patterns: Vec<String> = include.to_vec();
    if let Ok(t) = std::fs::read_to_string(root.join(".worktreeinclude")) { patterns.extend(t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#'))); }
    if patterns.is_empty() { return; }
    let ignored = git_out(root, &["ls-files", "--others", "--ignored", "--exclude-standard", "--directory"]).unwrap_or_default();
    for entry in ignored.lines().filter(|l| !l.is_empty()) {
        let rel = entry.trim_end_matches('/');
        let base = Path::new(rel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if rel.starts_with(RULE_DIR) || !patterns.iter().any(|g| glob_match(g, rel) || glob_match(g, &base)) { continue; }
        let _ = copy_all(&root.join(rel), &dir.join(rel));
    }
}
