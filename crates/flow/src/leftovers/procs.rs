//! Processes that run from a folder (a dev server a task's agent or reviewer started in its temporary folder), and
//! stopping them before the folder goes, as stopping a task ends its panes: this user's own processes only, never this
//! one or one it runs under. A process runs from a folder when its working folder or its program is in it (Linux:
//! /proc; macOS: `lsof`; Windows: sysinfo; anywhere else no process is listed).
use std::path::{Path, PathBuf};

fn inside(p: &Path, dir: &Path) -> bool { p.starts_with(dir) }
/// The process a process runs under.
fn parent_of(pid: i32) -> Option<i32> {
    #[cfg(target_os = "linux")] { std::fs::read_to_string(format!("/proc/{pid}/stat")).ok().and_then(|s| s.rfind(')').and_then(|i| s[i + 2..].split(' ').nth(1).and_then(|x| x.parse::<i32>().ok()))) }
    #[cfg(any(windows, target_os = "macos"))] { crate::sys::parent_of(pid as i64).map(|p| p as i32) }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))] { None }
}
/// A process and the ones it runs under, up to the first.
fn line_of(pid: i32) -> Vec<i32> {
    let mut v = vec![pid];
    for _ in 0..64 { match parent_of(*v.last().unwrap()) { Some(up) if up > 1 && !v.contains(&up) => v.push(up), _ => break } }
    v
}
/// This process and the ones it runs under.
pub fn own_line() -> Vec<i32> { line_of(std::process::id() as i32) }
/// A process that is gone, or a zombie that only waits for its parent to read it.
fn ended(pid: i32) -> bool { !crate::tern::procs::running(pid as i64) }
#[cfg(target_os = "linux")]
fn running_from(dir: &Path) -> Option<Vec<i32>> {
    use std::os::unix::fs::MetadataExt;
    let me = crate::sys::uid();
    let mut out = vec![];
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
        if e.metadata().map(|m| m.uid() != me).unwrap_or(true) { continue; }
        let link = |w: &str| std::fs::read_link(e.path().join(w)).ok().map(|p| PathBuf::from(p.display().to_string().trim_end_matches(" (deleted)")));
        if link("cwd").map(|p| inside(&p, dir)).unwrap_or(false) || link("exe").map(|p| inside(&p, dir)).unwrap_or(false) { out.push(pid); }
    }
    Some(out)
}
#[cfg(windows)]
fn running_from(dir: &Path) -> Option<Vec<i32>> {
    Some(crate::sys::process_folders().into_iter().filter(|(_, folders)| folders.iter().any(|f| inside(f, dir))).map(|(pid, _)| pid as i32).collect())
}
/// The processes of a `lsof` listing that run from `dir`; None when there was no listing (lsof missing or failing): the
/// system did not say, which is not the same as nothing running there.
#[cfg(any(target_os = "macos", test))]
fn from_listing(listing: Option<Vec<(i64, PathBuf)>>, dir: &Path) -> Option<Vec<i32>> {
    let mut out: Vec<i32> = listing?.into_iter().filter(|(_, p)| inside(p, dir)).map(|(pid, _)| pid as i32).collect();
    out.sort_unstable();
    out.dedup();
    Some(out)
}
/// macOS: the working folders and program files `lsof` lists for this user's processes (a process of another user is not listed).
#[cfg(target_os = "macos")]
fn running_from(dir: &Path) -> Option<Vec<i32>> { from_listing(crate::sys::process_paths(), dir) }
#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
fn running_from(_dir: &Path) -> Option<Vec<i32>> { Some(vec![]) }
#[cfg(test)]
thread_local! { pub static SAY_NOTHING: std::cell::Cell<bool> = std::cell::Cell::new(false); }
/// What runs from the folder now, this process and the ones it runs under left out; None where the system does not say
/// (macOS: `lsof` missing or failing on this call). An empty list is an answer, None is not: callers keep what they would remove.
pub fn in_folder_known(dir: &Path) -> Option<Vec<i32>> {
    #[cfg(test)] if SAY_NOTHING.with(|f| f.get()) { return None; }
    // Windows: a canonical path has a verbatim prefix that the process folders lack; plain_path strips it.
    let dir = crate::sys::plain_path(crate::sys::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()));
    let own = own_line();
    running_from(&dir).map(|v| v.into_iter().filter(|p| !own.contains(p)).collect())
}
/// Whether the system can say what runs from a folder, asked now.
pub fn folders_known() -> bool { in_folder_known(Path::new("/")).is_some() }
/// `in_folder_known`, where an unknown answer reads as none: only for what is named or ended, never for what is removed.
pub fn in_folder(dir: &Path) -> Vec<i32> { in_folder_known(dir).unwrap_or_default() }
/// What runs from the folder that does not run under `under` (a pane's shell: the task's own agent, at rest there).
pub fn in_folder_but(dir: &Path, under: Option<i32>) -> Vec<i32> {
    in_folder(dir).into_iter().filter(|p| under.map(|u| !line_of(*p).contains(&u)).unwrap_or(true)).collect()
}
/// Stop what runs from the folder: asked to end, then, a few seconds on, ended. How many there were; None where the system did not say what runs there.
pub fn stop_in(dir: &Path) -> Option<usize> {
    if std::fs::symlink_metadata(dir).map(|m| m.file_type().is_symlink()).unwrap_or(true) { return Some(0); } // never through a link
    let mut pids = in_folder_known(dir)?; // None: not said what runs there
    // On Windows the process that holds the folder is often a shell's child: a `cmd` runs its `ping` there, and the `ping` is the one that
    // keeps it. Its children go with the ones found in the folder.
    if cfg!(windows) { let mut i = 0; while i < pids.len() { for k in crate::sys::children(pids[i] as i64).unwrap_or_default() { let k = k as i32; if !pids.contains(&k) { pids.push(k); } } i += 1; } }
    end(&pids);
    Some(pids.len())
}
/// End processes: asked to end, then, a few seconds on, ended. Those that still run.
pub fn end(pids: &[i32]) -> Vec<i32> {
    for sig in [crate::sys::TERM_SIGNAL, crate::sys::KILL_SIGNAL] {
        let left: Vec<i32> = pids.iter().copied().filter(|p| !ended(*p)).collect();
        if left.is_empty() { break; }
        for p in &left { crate::tern::procs::signal(*p as i64, sig); }
        for _ in 0..30 { if left.iter().all(|p| ended(*p)) { break; } std::thread::sleep(std::time::Duration::from_millis(100)); }
    }
    pids.iter().copied().filter(|p| !ended(*p)).collect()
}
/// This user's processes started for a task, wherever they run now: their temporary folder (`TMPDIR`, which only a
/// task's agent and reviewers get, temp.rs) is in `tmp`. This program's own runs are left out. Linux only.
pub fn started_in(tmp: &Path) -> Vec<i32> {
    if !cfg!(target_os = "linux") { return vec![]; }
    let real = crate::sys::canonicalize(tmp).unwrap_or_else(|_| tmp.to_path_buf());
    let own = own_line();
    let me = crate::sys::uid();
    let mut out = vec![];
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
        if own.contains(&pid) || e.metadata().map(|m| crate::sys::owner_uid(&m) != me).unwrap_or(true) || ended(pid) { continue; }
        if this_program(pid) { continue; }
        let Ok(env) = std::fs::read(e.path().join("environ")) else { continue };
        if env.split(|b| *b == 0).any(|v| v.strip_prefix(b"TMPDIR=").map(|d| { let d = PathBuf::from(&*String::from_utf8_lossy(d)); inside(&d, tmp) || inside(&d, &real) }).unwrap_or(false)) { out.push(pid); }
    }
    out
}
/// Does the process run this program (the board's own runs: a keeper, a task's runner)? Linux only.
pub fn this_program(pid: i32) -> bool {
    let exe = |p: &str| std::fs::read_link(p).ok();
    cfg!(target_os = "linux") && exe("/proc/self/exe").is_some() && exe(&format!("/proc/{pid}/exe")) == exe("/proc/self/exe")
}
/// Does the process run under one of `under` (the shells of a task's panes)?
pub fn runs_under(pid: i32, under: &[i32]) -> bool { line_of(pid).iter().any(|p| under.contains(p)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_listing_that_failed_is_not_an_empty_one() {
        let d = Path::new("/w/t");
        assert_eq!(from_listing(None, d), None);
        assert_eq!(from_listing(Some(vec![]), d), Some(vec![]));
        let l = vec![(7, PathBuf::from("/w/t/a")), (7, PathBuf::from("/w/t")), (9, PathBuf::from("/x"))];
        assert_eq!(from_listing(Some(l), d), Some(vec![7]));
    }
}
