//! `tern-wingman install`, `update` and `uninstall` (HW-1 §7.3): the home's layout, the data schema's backup and restore, a release
//! archive checked before it is kept, the version installed again when a new one fails, and the boundary: nothing outside the home
//! except the plugin's link and the skill, and never herdr-wingman's home. The program is run as a person runs it (the built binary).
use crate::common::*;
use std::path::{Path, PathBuf};
use std::process::Command;
use tw_flow::install::{fetch, layout, schema};

const BIN: &str = env!("CARGO_BIN_EXE_tern-wingman");
/// The version this build is: the one the program installs, so a version bump needs no edit here.
const V: &str = env!("CARGO_PKG_VERSION");
/// The program with the world's environment, and a Tern that is not there (so nothing is linked in anyone's Tern).
fn run(args: &[&str]) -> (i32, String) {
    let out = Command::new(BIN).args(args).env("TERN_WINGMAN_TERN", "tern-that-is-not-there").env("TERN_WINGMAN_GH", "gh-that-is-not-there").output().unwrap();
    (out.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}
fn home() -> PathBuf { layout::home() }
fn archive(into: &Path, name: &str) -> PathBuf {
    let src = into.join("pack"); std::fs::create_dir_all(&src).unwrap();
    std::fs::copy(BIN, src.join(layout::exe_name())).unwrap();
    std::fs::write(src.join("LICENSE"), "MIT").unwrap();
    let file = into.join(name);
    let ok = Command::new("tar").args(["-a", "-cf"]).arg(&file).arg("-C").arg(&src).args([layout::exe_name(), "LICENSE"]).status().unwrap().success();
    assert!(ok, "tar made no archive");
    file
}

#[test]
fn a_release_is_named_listed_and_checked() {
    for (os, arch, want) in [("windows", "x86_64", "windows-x64"), ("linux", "x86_64", "linux-x64"), ("macos", "aarch64", "macos-arm64"), ("macos", "x86_64", "macos-x64")] {
        assert_eq!(fetch::target_of(os, arch), Some(want));
    }
    // An unreleased combination is refused, never answered with another platform's archive.
    for (os, arch) in [("linux", "aarch64"), ("windows", "aarch64"), ("macos", "x86"), ("freebsd", "x86_64"), ("macos", "")] {
        assert_eq!(fetch::target_of(os, arch), None, "{os} {arch}");
    }
    assert_eq!(fetch::asset_for("0.1.0", "windows-x64"), "tern-wingman-0.1.0-windows-x64.zip");
    assert_eq!(fetch::asset_for("0.1.0", "linux-x64"), "tern-wingman-0.1.0-linux-x64.tar.gz");
    assert_eq!(fetch::asset_for("0.1.0", "macos-arm64"), "tern-wingman-0.1.0-macos-arm64.tar.gz");
    assert_eq!(fetch::asset_for("0.1.0", "macos-x64"), "tern-wingman-0.1.0-macos-x64.tar.gz");
    assert!(fetch::asset("0.1.0").map(|a| a.starts_with("tern-wingman-0.1.0-")).unwrap_or(true));
    let sums = "AAA  other.zip\nabc123 *tern-wingman-0.1.0-linux-x64.tar.gz\n";
    assert_eq!(fetch::listed(sums, "tern-wingman-0.1.0-linux-x64.tar.gz").as_deref(), Some("abc123"));
    assert_eq!(fetch::listed(sums, "missing.zip"), None);
    assert_eq!(layout::version_ok("v0.1.0").as_deref(), Some("0.1.0"));
    assert_eq!(layout::version_ok("../x"), None);
    assert_eq!(layout::version_ok(""), None);
    let w = world();
    let f = w.base.join("f.bin"); std::fs::write(&f, "abc").unwrap();
    assert_eq!(fetch::sha256(&f).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert!(fetch::verify(&f, "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD").is_ok());
    assert!(fetch::verify(&f, "00").unwrap_err().msg.contains("does not match its checksum"));
}

#[test]
fn sha256_hashes_a_file_larger_than_one_read_chunk() {
    let w = world();
    let f = w.base.join("big.bin"); std::fs::write(&f, vec![b'a'; 1_000_000]).unwrap();
    assert_eq!(fetch::sha256(&f).unwrap(), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
}

#[test]
fn a_newer_schema_backs_the_data_up_and_an_older_program_restores_it() {
    let w = world();
    let (data, cfg) = (tw_flow::store::files::data_dir(), tw_flow::store::files::config_dir());
    std::fs::write(data.join("note.txt"), "v1 data").unwrap();
    std::fs::write(cfg.join("config.json"), "{\"a\":1}").unwrap();
    assert_eq!(schema::prepare(1, "0.1.0").unwrap(), schema::Outcome::Fresh);
    assert_eq!(schema::prepare(1, "0.1.0").unwrap(), schema::Outcome::Same);
    // A program with schema 2 meets schema 1 data: a dated backup of the data and the settings first.
    let schema::Outcome::Backed(dir) = schema::prepare(2, "0.2.0").unwrap() else { panic!("no backup") };
    assert!(dir.to_string_lossy().ends_with("-schema1"), "{dir:?}");
    assert_eq!(std::fs::read_to_string(dir.join("data/note.txt")).unwrap(), "v1 data");
    assert_eq!(std::fs::read_to_string(dir.join("settings/config.json")).unwrap(), "{\"a\":1}");
    assert_eq!(schema::stored(), Some(2));
    // The newer program works on: data it wrote is only in the new schema.
    std::fs::write(data.join("note.txt"), "v2 data").unwrap();
    // Rollback: the old program restores its backup, and saves what it replaces.
    let schema::Outcome::Restored(from) = schema::prepare(1, "0.1.0").unwrap() else { panic!("not restored") };
    assert_eq!(from, dir);
    assert_eq!(std::fs::read_to_string(data.join("note.txt")).unwrap(), "v1 data");
    assert_eq!(schema::stored(), Some(1));
    let saved: Vec<String> = std::fs::read_dir(layout::backups_dir()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with("-schema2")).collect();
    assert_eq!(saved.len(), 1, "the v2 data is kept: {saved:?}");
    assert_eq!(std::fs::read_to_string(layout::backups_dir().join(&saved[0]).join("data/note.txt")).unwrap(), "v2 data");
    drop(w);
}

#[test]
fn newer_data_with_no_backup_is_refused_and_left_as_it_is() {
    let _w = bare_world();
    let data = tw_flow::store::files::data_dir();
    schema::write(3, "0.3.0").unwrap();
    std::fs::write(data.join("note.txt"), "v3").unwrap();
    let e = schema::prepare(1, "0.1.0").unwrap_err();
    assert!(e.msg.contains("schema 3") && e.msg.contains("no backup of schema 1"), "{}", e.msg);
    assert_eq!(schema::stored(), Some(3));
    assert_eq!(std::fs::read_to_string(data.join("note.txt")).unwrap(), "v3");
}

#[test]
fn install_keeps_the_program_and_its_matching_plugin_in_the_home() {
    let w = world();
    let (code, said) = run(&["install", "--no-link"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("Not linked (--no-link). Run: tern plugin link"), "{said}");
    let (exe, pkg) = (layout::exe(V), layout::plugin_dir(V));
    assert!(exe.is_file());
    assert_eq!(std::fs::read_to_string(pkg.join("binary.txt")).unwrap(), exe.display().to_string());
    assert_eq!(std::fs::read_to_string(pkg.join("home.txt")).unwrap(), home().display().to_string());
    for (n, t) in tern_wingman::PLUGIN_FILES { assert_eq!(std::fs::read_to_string(pkg.join(n)).unwrap(), *t, "{n}"); }
    assert_eq!(schema::stored(), Some(schema::SCHEMA));
    let skill = w.base.join("pi/skills/tern-wingman/SKILL.md");
    assert!(std::fs::read_to_string(&skill).unwrap().contains("name: tern-wingman"), "skill in {skill:?}");
    // The kept program is the one that is installed: its doctor finds the package its own.
    assert_eq!(layout::kept(), [V]);
    // Again: the same result, nothing duplicated.
    assert_eq!(run(&["install", "--no-link"]).0, 0);
}

#[test]
fn a_link_that_fails_says_how_to_do_it_by_hand() {
    let _w = bare_world();
    let (code, said) = run(&["install"]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("the files are in place, link them with: tern plugin link"), "{said}");
    assert!(layout::exe(V).is_file());
}

#[test]
fn an_archive_with_a_wrong_checksum_is_not_kept() {
    let w = world();
    let a = archive(&w.base, &format!("rel.{}", if cfg!(windows) { "zip" } else { "tar.gz" }));
    let (code, said) = run(&["update", "--archive", &a.display().to_string(), "--sha256", "00ff"]);
    assert_eq!(code, 1);
    assert!(said.contains("does not match its checksum"), "{said}");
    assert!(layout::kept().is_empty(), "nothing was kept");
    let (code, said) = run(&["update", "--archive", &a.display().to_string()]);
    assert_eq!(code, 1);
    assert!(said.contains("needs its checksum"), "{said}");
}

#[test]
fn update_keeps_a_checked_archive_and_runs_its_own_install() {
    let w = world();
    let a = archive(&w.base, &format!("rel.{}", if cfg!(windows) { "zip" } else { "tar.gz" }));
    let sha = fetch::sha256(&a).unwrap();
    let (code, said) = run(&["update", "--archive", &a.display().to_string(), "--sha256", &sha, "--no-link"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains(&format!("tern-wingman {V} is kept in")) && said.contains(&format!("{V} → {V}")), "{said}");
    assert!(layout::exe(V).is_file() && layout::bin_dir(V).join("LICENSE").is_file());
    assert!(layout::plugin_dir(V).join("binary.txt").is_file());
    // A version that is kept is switched to without fetching (gh is not there): the rollback.
    let (code, said) = run(&["update", "--to", V, "--no-link"]);
    assert_eq!(code, 0, "{said}");
    // A version that is not kept needs the release (gh is not there): refused, and the installed one stays.
    let (code, said) = run(&["update", "--to", "0.0.1", "--no-link"]);
    assert_eq!(code, 1);
    assert!(said.contains("gh-that-is-not-there"), "{said}");
    assert_eq!(layout::kept(), [V]);
    assert_eq!(run(&["update", "--to", "../x"]).0, 1);
}

#[cfg(unix)]
#[test]
fn a_new_version_that_fails_to_install_leaves_the_installed_one_in_place() {
    use std::os::unix::fs::PermissionsExt;
    let _w = bare_world();
    assert_eq!(run(&["install", "--no-link"]).0, 0);
    let bad = layout::exe("99.0.0");
    std::fs::create_dir_all(bad.parent().unwrap()).unwrap();
    std::fs::write(&bad, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (code, said) = run(&["update", "--to", "99.0.0", "--no-link"]);
    assert_eq!(code, 1);
    assert!(said.contains(&format!("99.0.0 could not be installed; {V} is installed again")), "{said}");
    assert_eq!(std::fs::read_to_string(layout::plugin_dir(V).join("binary.txt")).unwrap(), layout::exe(V).display().to_string());
}

#[test]
fn uninstall_removes_the_home_only_for_an_installed_one_and_after_yes() {
    let w = world();
    let (code, said) = run(&["uninstall", "--yes"]);
    assert_eq!(code, 1);
    assert!(said.contains("not an installed Tern Wingman home"), "{said}");
    assert!(home().exists());
    assert_eq!(run(&["install", "--no-link"]).0, 0);
    let skill = w.base.join("pi/skills/tern-wingman/SKILL.md");
    assert!(skill.exists());
    // Without a terminal answer the home is kept.
    let out = Command::new(BIN).arg("uninstall").env("TERN_WINGMAN_TERN", "tern-that-is-not-there").stdin(std::process::Stdio::null()).output().unwrap();
    assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("kept"), "{}", String::from_utf8_lossy(&out.stdout));
    assert!(home().join("install.json").exists());
    let (code, said) = run(&["uninstall", "--yes"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("The plugin was not unlinked") && said.contains("tern plugin unlink wingman"), "{said}");
    assert!(!home().exists() && !skill.exists(), "{said}");
}

#[test]
fn uninstall_never_follows_a_link_out_of_the_home() {
    let w = world();
    assert_eq!(run(&["install", "--no-link"]).0, 0);
    let outside = w.base.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "mine").unwrap();
    let inner = home().join("worktrees/repo/1-x/node_modules");
    std::fs::create_dir_all(&inner).unwrap();
    let link = inner.join("linked");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    #[cfg(windows)]
    {
        // A junction needs no privilege, a symlink does.
        let st = Command::new("cmd").args(["/C", "mklink", "/J"]).arg(link.to_string_lossy().replace('/', "\\")).arg(outside.to_string_lossy().replace('/', "\\")).output().unwrap();
        assert!(st.status.success(), "{}", String::from_utf8_lossy(&st.stdout));
    }
    let (code, said) = run(&["uninstall", "--yes"]);
    assert_eq!(code, 0, "{said}");
    assert!(!home().exists(), "{said}");
    assert_eq!(std::fs::read_to_string(outside.join("keep.txt")).unwrap(), "mine");
}

#[test]
fn herdr_wingmans_home_is_never_touched() {
    let w = world();
    let old = w.base.join(".herdr-wingman");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("install.json"), "{\"schema\":1}").unwrap();
    for cmd in ["install", "update", "uninstall"] {
        let out = Command::new(BIN).args([cmd, "--yes"]).env("TERN_WINGMAN_HOME", &old).env("TERN_WINGMAN_TERN", "tern-that-is-not-there").output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{cmd}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("is herdr-wingman's"), "{cmd}: {}", String::from_utf8_lossy(&out.stderr));
    }
    let names: Vec<String> = std::fs::read_dir(&old).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["install.json"]);
    assert_eq!(std::fs::read_to_string(old.join("install.json")).unwrap(), "{\"schema\":1}");
}

#[test]
fn the_program_the_manifest_and_the_host_half_are_one_version() {
    let v = tw_flow::store::files::VERSION;
    let toml = tern_wingman::PLUGIN_FILES.iter().find(|(n, _)| *n == "plugin.toml").unwrap().1;
    assert!(toml.lines().any(|l| l.trim() == format!("version = \"{v}\"")), "plugin.toml names another version than {v}");
    let host = tern_wingman::PLUGIN_FILES.iter().find(|(n, _)| *n == "host.luau").unwrap().1;
    assert!(host.lines().any(|l| l.trim() == format!("local VERSION = \"{v}\"")), "host.luau names another version than {v}");
}
