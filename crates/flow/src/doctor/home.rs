//! This program and its home, for `doctor`: the version that runs and where, the home folder being Tern Wingman's own (never
//! herdr-wingman's, which a Tern Wingman never reads or writes), the folder holding data being writable, and the worktree of
//! each task at work being there. Nothing is changed here.
use super::Found;
use crate::json::*;
use crate::store::marks::tilde;
use std::path::{Path, PathBuf};

/// A task at work whose worktree is not usable: its id as said, the folder, and what is wrong with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken { pub id: String, pub path: PathBuf, pub gone: bool }
/// What is looked at.
pub struct Here { pub exe: PathBuf, pub version: String, pub home: PathBuf, pub data: PathBuf, pub writable: bool }
pub fn here() -> Here {
    let data = crate::store::files::data_dir();
    let home = crate::store::files::absolute(&crate::store::files::home_dir());
    // Another installation's home is never touched: no folder made, no probe written.
    let writable = !is_herdr_wingman(&home) && !is_herdr_wingman(&data) && std::fs::create_dir_all(&data).is_ok() && data.metadata().is_ok_and(|m| !m.permissions().readonly()) && {
        let probe = data.join(format!(".doctor-{}", std::process::id()));
        let ok = std::fs::write(&probe, b"").is_ok();
        let _ = std::fs::remove_file(&probe);
        ok
    };
    Here { exe: crate::sys::plain_path(crate::sys::canonicalize(crate::store::files::bin()).unwrap_or_else(|_| crate::store::files::bin())), version: crate::store::files::VERSION.into(), home, data, writable }
}
fn t(p: &Path) -> String { tilde(&p.display().to_string()) }
/// Whether a path is herdr-wingman's: a folder named for it, or inside one.
pub fn is_herdr_wingman(p: &Path) -> bool { p.components().any(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase() == ".herdr-wingman") }
/// Whether the home or data folder is herdr-wingman's.
pub fn foreign(h: &Here) -> bool { is_herdr_wingman(&h.home) || is_herdr_wingman(&h.data) }
pub fn check(h: &Here) -> Vec<Found> {
    let mut out = vec![Found::ok(format!("tern-wingman {}: {}", h.version, t(&h.exe)))];
    if foreign(h) {
        out.push(Found::bad(format!("The home folder {} is herdr-wingman's: Tern Wingman keeps its own state apart from it", t(&h.home)),
            "Unset TERN_WINGMAN_HOME / TERN_WINGMAN_DATA_DIR (or point them at a folder of Tern Wingman's own; the default is ~/.tern-wingman)"));
    } else if !h.writable {
        out.push(Found::bad(format!("The data folder {} cannot be written to", t(&h.data)), "Check its permissions, or choose another folder with TERN_WINGMAN_HOME"));
    } else { out.push(Found::ok(format!("Home {} is Tern Wingman's own, and its data folder can be written", t(&h.home)))); }
    out
}
/// Each task at work whose worktree is gone, or is a folder that is no worktree.
pub fn ask() -> Vec<Broken> {
    let keys = crate::store::keys::repo_keys();
    crate::store::tasks::list(crate::store::tasks::ListOpts { attempts: true, ..Default::default() }).into_iter()
        .filter(|t| t.s("stage") != "done" && !t.b("archivedAt") && t.b("worktree")).filter_map(|t| {
            // The worktree as recorded: `sync::tree_of` gives "" for one that is gone. A task working in the human's own checkout has none of its own.
            let p = PathBuf::from(t.s("worktree"));
            if crate::store::files::absolute(&p) == crate::store::files::absolute(&crate::store::repos::folder_of(t.s("id"))) { return None; }
            let gone = !p.exists();
            (gone || !p.join(".git").exists()).then(|| Broken { id: crate::store::keys::say_id(t.s("id"), &keys), path: p, gone })
        }).collect()
}
pub fn check_trees(broken: &[Broken]) -> Vec<Found> {
    if broken.is_empty() { return vec![Found::ok("Every task at work has its worktree")]; }
    broken.iter().map(|b| if b.gone {
        Found::bad(format!("The worktree of {} is gone: {}", b.id, t(&b.path)), format!("Look at the task: tern-wingman details {}; then start it again (tern-wingman delegate {} --now) or put it away (tern-wingman archive {})", b.id, b.id, b.id))
    } else {
        Found::bad(format!("The worktree of {} is not a git worktree any more: {}", b.id, t(&b.path)), "Look in that folder before anything else: nothing was changed")
    }).collect()
}
