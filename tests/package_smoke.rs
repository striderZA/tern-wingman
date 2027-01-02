//! [real programs] The local-only packaging smoke (`scripts/package-smoke.sh`): it builds the `package-smoke` profile
//! (release without LTO, 16 codegen units), writes a clearly named non-release archive into `dist-smoke/` with a
//! marker, never creates `dist/`, and `release-check.sh --dist` rejects smoke names and marker-carrying archives. A fake
//! cargo and the real program keep the test hermetic. Runs on Windows (git-bash) and Linux.
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(unix)]
fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}
#[cfg(not(unix))]
fn executable(_path: &Path) {}

/// A path as a POSIX shell sees it: forward slashes on Windows, unchanged on Unix.
fn sh_path(p: &Path) -> String { p.display().to_string().replace('\\', "/") }

/// The tar the scripts use: Windows' bsdtar (it makes and reads the zip too), GNU tar elsewhere.
fn tar() -> Command {
    #[cfg(windows)]
    {
        let root = std::env::var("SYSTEMROOT").unwrap_or_else(|_| "C:/Windows".to_string());
        Command::new(format!("{root}/System32/tar.exe"))
    }
    #[cfg(not(windows))]
    {
        Command::new("tar")
    }
}

fn tar_list(path: &Path) -> String {
    let mut c = tar();
    if cfg!(windows) { c.arg("-tf"); } else { c.arg("-tzf"); }
    let o = c.arg(path).output().unwrap();
    assert!(o.status.success(), "tar {path:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// A worktree laid out as this one is, with the packaging scripts and a fake cargo that writes a fake program.
struct Repo { dir: PathBuf, log: PathBuf }

impl Repo {
    fn new() -> Repo {
        let dir = std::env::temp_dir().join(format!("tw-package-smoke-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::create_dir_all(dir.join("plugin")).unwrap();
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for f in ["scripts/package-smoke.sh", "scripts/target-dir.sh", "scripts/release-check.sh"] {
            std::fs::copy(root.join(f), dir.join(f)).unwrap();
        }
        let version = env!("CARGO_PKG_VERSION");
        for (path, text) in [
            ("Cargo.toml", format!("[workspace.package]\nversion = \"{version}\"\n")),
            ("Cargo.lock", format!("[[package]]\nname = \"tern-wingman\"\nversion = \"{version}\"\n")),
            ("plugin/plugin.toml", format!("version = \"{version}\"\n")),
            ("plugin/host.luau", format!("local VERSION = \"{version}\"\n")),
            ("LICENSE", "MIT\n".to_string()),
            ("THIRD-PARTY-NOTICES", "notices\n".to_string()),
            ("README.md", "readme\n".to_string()),
        ] {
            std::fs::write(dir.join(path), text).unwrap();
        }
        let log = dir.join("cargo.log");
        let cargo = dir.join("bin/cargo");
        let exe = if cfg!(windows) { "tern-wingman.exe" } else { "tern-wingman" };
        // The fake program is the real binary, so it runs as a native executable on Windows too.
        let text = format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$TW_FAKE_CARGO_LOG\"\nmkdir -p target/package-smoke\ncp \"$TW_FAKE_PROGRAM\" \"target/package-smoke/{exe}\"\n");
        std::fs::write(&cargo, text).unwrap();
        executable(&cargo);
        Repo { dir, log }
    }

    /// Runs `sh <args>` from the worktree root with the fake cargo first on PATH; returns (success, stdout+stderr).
    fn run(&self, args: &[&str]) -> (bool, String) {
        let _ = std::fs::remove_file(&self.log);
        let mut path = vec![self.dir.join("bin")];
        path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
        let o = Command::new("sh")
            .args(args)
            .current_dir(&self.dir)
            .env("PATH", std::env::join_paths(path).unwrap())
            .env("TW_FAKE_CARGO_LOG", sh_path(&self.log))
            .env("TW_FAKE_PROGRAM", sh_path(Path::new(env!("CARGO_BIN_EXE_tern-wingman"))))
            .env_remove("CARGO_TARGET_DIR")
            .output()
            .unwrap();
        (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
    }

    fn cargo_calls(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(str::to_string).collect()
    }
}

impl Drop for Repo {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); }
}

fn sha256(path: &Path) -> String {
    let o = Command::new("sha256sum").arg(sh_path(path)).output().unwrap();
    assert!(o.status.success(), "sha256sum {path:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).split_whitespace().next().unwrap().to_string()
}

#[test]
// Runs the scripts through sh with a fake cargo: needs sh on PATH (git-bash on Windows).
fn real_programs_smoke_builds_a_marked_non_release_archive_outside_dist_and_release_check_rejects_it() {
    let r = Repo::new();
    let version = env!("CARGO_PKG_VERSION");
    let program = if cfg!(windows) { "tern-wingman.exe" } else { "tern-wingman" };
    let ext = if cfg!(windows) { "zip" } else { "tar.gz" };
    let (ok, out) = r.run(&["scripts/package-smoke.sh"]);
    assert!(ok, "{out}");
    assert_eq!(r.cargo_calls(), ["build --profile package-smoke --locked"], "the smoke build must use its own profile");
    assert!(out.contains("package-smoke: ok"), "{out}");
    assert!(!r.dir.join("dist").exists(), "the smoke script must not write into dist/");

    let smoke = r.dir.join("dist-smoke");
    let archives: Vec<_> = std::fs::read_dir(&smoke).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(&format!(".{ext}"))).collect();
    assert_eq!(archives.len(), 1, "{archives:?}");
    let archive_name = &archives[0];
    assert!(archive_name.starts_with(&format!("tern-wingman-smoke-NOT-FOR-RELEASE-{version}-")), "{archive_name}");
    let archive = smoke.join(archive_name);
    let sum = std::fs::read_to_string(smoke.join(format!("{archive_name}.sha256"))).unwrap();
    assert_eq!(sum.trim(), format!("{}  {archive_name}", sha256(&archive)), "the .sha256 must match the archive");

    let list = tar_list(&archive);
    for want in ["LICENSE", "THIRD-PARTY-NOTICES", "README.md", program, "SMOKE-NOT-FOR-RELEASE.txt"] {
        assert!(list.lines().any(|l| l.trim_start_matches("./") == want), "archive lacks {want}: {list}");
    }

    // A smoke-named file dropped into dist/ fails release-check --dist as not for the release version.
    let dist = r.dir.join("dist");
    std::fs::create_dir_all(&dist).unwrap();
    let smoke_in_dist = dist.join(archive_name);
    std::fs::copy(&archive, &smoke_in_dist).unwrap();
    let (ok, out) = r.run(&["scripts/release-check.sh", version, "--dist"]);
    assert!(!ok, "release-check must reject a smoke-named archive in dist/: {out}");
    assert!(out.contains(&format!("is not for {version}")), "{out}");

    // A marker-carrying smoke archive renamed as a release archive is rejected by the marker check.
    std::fs::remove_file(&smoke_in_dist).unwrap();
    let renamed = dist.join(format!("tern-wingman-{version}-linux-x64.tar.gz"));
    std::fs::copy(&archive, &renamed).unwrap();
    let hex = sha256(&renamed);
    std::fs::write(dist.join(format!("tern-wingman-{version}-linux-x64.tar.gz.sha256")), format!("{hex}  tern-wingman-{version}-linux-x64.tar.gz\n")).unwrap();
    let (ok, out) = r.run(&["scripts/release-check.sh", version, "--dist"]);
    assert!(!ok, "release-check must reject a renamed smoke archive: {out}");
    assert!(out.contains("is a local smoke archive, not a release"), "{out}");

    // A marker-free archive under a release name gets no smoke complaint (it still fails for the missing Windows archive).
    let clean = r.dir.join("clean");
    std::fs::create_dir_all(&clean).unwrap();
    for f in ["LICENSE", "THIRD-PARTY-NOTICES", "README.md"] {
        std::fs::copy(r.dir.join(f), clean.join(f)).unwrap();
    }
    std::fs::write(clean.join("tern-wingman"), "program\n").unwrap();
    let o = tar().args(["-czf", renamed.to_str().unwrap(), "-C", clean.to_str().unwrap(), "."]).output().unwrap();
    assert!(o.status.success(), "tar: {}", String::from_utf8_lossy(&o.stderr));
    let hex = sha256(&renamed);
    std::fs::write(dist.join(format!("tern-wingman-{version}-linux-x64.tar.gz.sha256")), format!("{hex}  tern-wingman-{version}-linux-x64.tar.gz\n")).unwrap();
    let (ok, out) = r.run(&["scripts/release-check.sh", version, "--dist"]);
    assert!(!ok, "dist lacks the Windows archive and installers: {out}");
    assert!(!out.contains("local smoke archive"), "a marker-free release archive must not be called smoke: {out}");
}
