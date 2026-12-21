//! The tests never touch the user's real board: under them the store refuses the real ~/.tern-wingman and the old
//! ~/.herdr-wingman home (never read or written), loudly. TERN_WINGMAN_TESTING says the tests run (scripts/check.sh sets
//! it, with a scratch TERN_WINGMAN_HOME). A board folder that is in one of them then stops the run there, before anything
//! is read or written in it: a fake task in your board (`probe/12`, HP-172) came from a run that believed it had a folder
//! of its own (docs/testing.md).
use std::path::{Path, PathBuf};

pub const TESTING: &str = "TERN_WINGMAN_TESTING";
/// The old program's home, under the user's home: never read or written by Tern Wingman.
const OLD_HOME: &str = ".herdr-wingman";
pub fn testing() -> bool { std::env::var_os(TESTING).is_some_and(|v| !v.is_empty()) }
/// The user's own home folder, from the system's list of users: what HOME says can be a test's.
pub fn real_home() -> Option<PathBuf> { crate::sys::passwd_home().filter(|d| !d.is_empty()).map(PathBuf::from) }
/// The folders no test may use: the real board and the old program's home.
fn refused() -> Vec<PathBuf> { real_home().map(|h| vec![h.join(super::files::HOME_NAME), h.join(OLD_HOME)]).unwrap_or_default() }
/// A board folder, as it is: refused under the tests when it is in a refused folder (a link to it too).
pub fn guard(p: PathBuf) -> PathBuf { guard_when(testing(), p) }
fn guard_when(on: bool, p: PathBuf) -> PathBuf {
    if !on { return p; }
    for real in refused() {
        if inside(&p, &real) {
            panic!("Under the tests the board's folder may not be the real one: {} is in {}. A test keeps its board in a temporary folder: world() in tests/common, or TERN_WINGMAN_HOME set to a scratch folder (and TERN_WINGMAN_DATA_DIR, TERN_WINGMAN_CONFIG_DIR and TERN_WINGMAN_REPORTS_DIR unset or scratch too). {TESTING} is set, by scripts/check.sh.", p.display(), real.display());
        }
    }
    p
}
fn inside(p: &Path, real: &Path) -> bool {
    let p = super::files::absolute(p);
    p.starts_with(real) || resolved(&p).starts_with(resolved(real))
}
/// The path with every link in the part of it that exists followed: the rest may not be there yet.
fn resolved(p: &Path) -> PathBuf {
    let mut rest = vec![];
    let mut at = p;
    loop {
        if let Ok(c) = crate::sys::canonicalize(at) { return rest.iter().rev().fold(c, |c, x| c.join(x)); }
        match (at.parent(), at.file_name()) { (Some(up), Some(name)) => { rest.push(name.to_os_string()); at = up; } _ => return p.to_path_buf() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_refuses_the_real_board_and_the_old_home_when_testing() {
        let home = real_home().expect("the user's home folder");
        for dir in [home.join(super::super::files::HOME_NAME), home.join(OLD_HOME)] {
            let child = dir.join("probe");
            assert_eq!(guard_when(false, child.clone()), child, "untouched while not testing");
            for p in [dir.clone(), child] {
                let refused = std::panic::catch_unwind(|| guard_when(true, p.clone())).is_err();
                assert!(refused, "{} must be refused under the tests", p.display());
            }
        }
    }
}
