//! [real repo] Every shell script under `scripts/` is LF in the working tree and checked out as LF by git, so a
//! `core.autocrlf=true` Windows checkout runs them without manual conversion (`sh scripts/check.sh`). A CRLF script
//! fails this check.
use std::path::{Path, PathBuf};
use std::process::Command;

/// All `*.sh` files under `root/scripts`, recursively, sorted by their `/`-separated path from `root`.
fn scripts(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, out); }
            else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("sh")) { out.push(p); }
        }
    }
    let mut out = Vec::new();
    walk(&root.join("scripts"), &mut out);
    out.sort();
    out
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// The shell scripts that contain any CR byte (CRLF or a bare CR line ending), named as `/` paths from `root`.
fn crlf_scripts(root: &Path) -> Vec<String> {
    scripts(root).into_iter().filter(|p| std::fs::read(p).map(|b| b.contains(&b'\r')).unwrap_or(false)).map(|p| rel(root, &p)).collect()
}

#[test]
fn real_repo_scripts_are_lf_in_the_worktree_and_check_out_as_lf() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(crlf_scripts(root), Vec::<String>::new(), "shell scripts must use LF line endings (see .gitattributes)");
    let files = scripts(root);
    assert!(!files.is_empty(), "no shell scripts found under scripts/");
    let names: Vec<String> = files.iter().map(|p| rel(root, p)).collect();
    let o = Command::new("git").args(["check-attr", "eol", "--"]).args(&names).current_dir(root).output().unwrap();
    assert!(o.status.success(), "git check-attr failed: {}", String::from_utf8_lossy(&o.stderr));
    let out = String::from_utf8_lossy(&o.stdout);
    for line in out.lines() {
        assert!(line.ends_with(": eol: lf"), "every script needs eol=lf in .gitattributes, got: {line}");
    }
}

#[test]
fn crlf_script_is_reported() {
    let dir = std::env::temp_dir().join(format!("tw-script-line-endings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("scripts/nested")).unwrap();
    std::fs::write(dir.join("scripts/ok.sh"), "#!/bin/sh\necho ok\n").unwrap();
    std::fs::write(dir.join("scripts/nested/crlf.sh"), "#!/bin/sh\r\necho bad\r\n").unwrap();
    std::fs::write(dir.join("scripts/notes.txt"), "not a shell script\r\n").unwrap();
    assert_eq!(crlf_scripts(&dir), ["scripts/nested/crlf.sh"]);
    let _ = std::fs::remove_dir_all(&dir);
}
