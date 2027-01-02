//! [real programs] The local edit/test path's profile choice (`scripts/check.sh --quick`, `scripts/check-sharded.sh --quick`):
//! --quick puts `--profile quick` on every cargo call; without it the dev profile stays the final gate; the test-name filter
//! is passed through. A fake cargo records its arguments. Runs on Windows (git-bash) and Linux.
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

/// A worktree laid out as this one is, with the check scripts and a fake cargo that logs each call.
struct Repo { dir: PathBuf, log: PathBuf }

impl Repo {
    fn new() -> Repo {
        let dir = std::env::temp_dir().join(format!("tw-check-quick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for f in ["scripts/check.sh", "scripts/check-sharded.sh", "scripts/target-dir.sh"] {
            std::fs::copy(root.join(f), dir.join(f)).unwrap();
        }
        std::fs::write(dir.join("scripts/plugin-click-test.sh"), "#!/bin/sh\necho 'plugin-click-test: ok'\n").unwrap();
        let exe = dir.join("fake-test");
        std::fs::write(&exe, "#!/bin/sh\nif [ \"${1:-}\" = --list ]; then echo 'case: test'; exit 0; fi\necho 'test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out'\n").unwrap();
        executable(&exe);
        let log = dir.join("cargo.log");
        // The fake cargo writes one compiler-artifact line pointing at the fake test binary in this folder.
        let cargo = dir.join("bin/cargo");
        let text = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$TW_FAKE_CARGO_LOG\"\ncase \" $* \" in\n  *\" --message-format=json-render-diagnostics \"*)\n    printf '{{\"reason\":\"compiler-artifact\",\"profile\":{{\"test\":true}},\"executable\":\"{}\",\"manifest_path\":\"{}/Cargo.toml\"}}\\n'\n    ;;\nesac\n",
            sh_path(&exe), sh_path(&dir)
        );
        std::fs::write(&cargo, text).unwrap();
        executable(&cargo);
        Repo { dir, log }
    }

    /// Runs a script from the worktree root and returns the cargo argument lines it logged.
    fn run(&self, args: &[&str]) -> Vec<String> {
        let _ = std::fs::remove_file(&self.log);
        let mut path = vec![self.dir.join("bin")];
        path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
        let o = Command::new("sh")
            .args(args)
            .current_dir(&self.dir)
            .env("PATH", std::env::join_paths(path).unwrap())
            .env("TW_FAKE_CARGO_LOG", sh_path(&self.log))
            .env_remove("CARGO_TARGET_DIR")
            .output()
            .unwrap();
        assert!(o.status.success(), "{} {}: {}", args.join(" "), String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(str::to_string).collect()
    }
}

impl Drop for Repo {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); }
}

#[test]
// Runs the scripts through sh and a fake cargo shell script: needs sh on PATH (git-bash on Windows).
fn real_programs_quick_selects_the_quick_profile_and_the_default_keeps_the_dev_profile() {
    let r = Repo::new();
    assert_eq!(r.run(&["scripts/check.sh", "target_dir_script"]), ["check --workspace --all-targets", "test --workspace target_dir_script"]);
    assert_eq!(r.run(&["scripts/check.sh", "--quick", "target_dir_script"]),
        ["check --profile quick --workspace --all-targets", "test --profile quick --workspace target_dir_script"]);
    assert_eq!(r.run(&["scripts/check.sh", "--quick"]), ["check --profile quick --workspace --all-targets", "test --profile quick --workspace"]);
    assert_eq!(r.run(&["scripts/check-sharded.sh", "case"]),
        ["check --workspace --all-targets", "test --workspace --no-run --message-format=json-render-diagnostics"]);
    assert_eq!(r.run(&["scripts/check-sharded.sh", "--quick", "case"]),
        ["check --profile quick --workspace --all-targets", "test --profile quick --workspace --no-run --message-format=json-render-diagnostics"]);
}
