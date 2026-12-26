//! [real programs] The build scripts' target folder (`scripts/target-dir.sh`): a set CARGO_TARGET_DIR becomes a folder of its
//! own for each worktree, so two worktrees never build in one folder (WNG-51 section 5: a shared folder reported one
//! worktree's build as fresh for the other). Unset, nothing changes: cargo builds in the worktree's own target/.
use std::path::{Path, PathBuf};
use std::process::Command;

/// CARGO_TARGET_DIR after the helper runs in `root`, with `set` in the environment (None: unset).
fn after_helper(root: &Path, set: Option<&str>) -> String {
    let mut c = Command::new("sh");
    c.args(["-c", ". scripts/target-dir.sh; printf '%s' \"${CARGO_TARGET_DIR-}\""]).current_dir(root);
    match set {
        Some(v) => { c.env("CARGO_TARGET_DIR", v); }
        None => { c.env_remove("CARGO_TARGET_DIR"); }
    }
    let o = c.output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// A folder laid out as a worktree is, with the helper in its scripts folder.
fn worktree(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tw-target-dir-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/target-dir.sh"), dir.join("scripts/target-dir.sh")).unwrap();
    dir
}

#[test]
fn real_programs_a_set_target_dir_is_one_folder_per_worktree_and_unset_stays_the_worktree_default() {
    let (a, b) = (worktree("a"), worktree("b"));
    let base = std::env::temp_dir().join(format!("tw-target-base-{}", std::process::id())).display().to_string();
    let (pa, pb) = (after_helper(&a, Some(&base)), after_helper(&b, Some(&base)));
    assert_ne!(pa, pb, "two worktrees must not share one folder");
    assert!(pa.starts_with(&base) && pb.starts_with(&base), "{pa} / {pb} is not under {base}");
    assert!(pa.contains(a.file_name().unwrap().to_str().unwrap()), "{pa} does not name its worktree");
    assert_eq!(after_helper(&a, Some(&base)), pa, "the same worktree gets the same folder every run");
    assert_eq!(after_helper(&a, None), "", "unset stays unset: cargo builds in the worktree's target/");
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}
