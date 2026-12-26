//! Getting a release: its archive and checksum list from GitHub (`gh release download`), the checksum verified, the archive
//! unpacked with the system's `tar` (Windows 10 and later, Linux and macOS ship one that reads both .zip and .tar.gz), and
//! the program inside it asked for its version before it is kept. Release archives are named by `asset`.
use crate::err::Res;
use crate::fail;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The GitHub repository releases come from (`--repo` names another).
pub const REPO: &str = "striderZA/tern-wingman";
/// The platform a release names for an operating system and an architecture (`std::env::consts::{OS, ARCH}`), or None
/// where no release is made: `windows-x64`, `linux-x64`, `macos-arm64`, `macos-x64`.
pub fn target_of(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Some("windows-x64"),
        ("linux", "x86_64") => Some("linux-x64"),
        ("macos", "aarch64") => Some("macos-arm64"),
        ("macos", "x86_64") => Some("macos-x64"),
        _ => None,
    }
}
/// The platform as a release names it, for the machine this runs on.
pub fn target() -> Res<&'static str> {
    match target_of(std::env::consts::OS, std::env::consts::ARCH) {
        Some(t) => Ok(t),
        None => fail!("no release is made for {} on {}: build it from source, or give the archive with --archive", std::env::consts::OS, std::env::consts::ARCH),
    }
}
/// The archive of a release for a platform of `target_of`.
pub fn asset_for(version: &str, target: &str) -> String { format!("tern-wingman-{version}-{target}.{}", if target.starts_with("windows") { "zip" } else { "tar.gz" }) }
/// The archive of a release for this platform.
pub fn asset(version: &str) -> Res<String> { Ok(asset_for(version, target()?)) }
/// The checksum list every release carries: `<sha256>  <file>` a line.
pub const SUMS: &str = "SHA256SUMS";

pub fn sha256(file: &Path) -> Res<String> {
    let mut f = std::fs::File::open(file)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 { break; }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
/// `file`'s digest against `expected` (hex, any case).
pub fn verify(file: &Path, expected: &str) -> Res<()> {
    let got = sha256(file)?;
    if got != expected.trim().to_ascii_lowercase() { fail!("{} does not match its checksum (expected {}, got {got}): it is not kept", file.display(), expected.trim()); }
    Ok(())
}
/// The digest `sums` lists for `name` (`<hex>  name` or `<hex> *name`).
pub fn listed(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| { let (h, f) = l.trim().split_once(char::is_whitespace)?; (f.trim().trim_start_matches('*') == name && !h.is_empty()).then(|| h.to_string()) })
}
fn gh_run(args: &[&str]) -> Res<String> {
    let program = std::env::var("TERN_WINGMAN_GH").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "gh".into());
    let child = Command::new(&program).args(args).env("GH_PROMPT_DISABLED", "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        .map_err(|e| crate::err::Error::new(format!("{program} could not start ({e}): install the GitHub CLI and sign in, or give the archive with --archive")))?;
    let ran = crate::proc::wait_with_timeout(child, 300_000)?;
    if ran.status != 0 { fail!("`gh {}` failed: {}", args.join(" "), ran.stderr.trim()); }
    Ok(ran.stdout)
}
/// The version of a repository's latest release.
pub fn latest(repo: &str) -> Res<String> {
    let tag = gh_run(&["release", "view", "--repo", repo, "--json", "tagName", "--jq", ".tagName"])?;
    match super::layout::version_ok(&tag) { Some(v) => Ok(v), None => fail!("{repo} names no release") }
}
/// The release's archive and checksum list, downloaded into `dir`; the archive is verified against the list.
pub fn download(repo: &str, version: &str, dir: &Path) -> Res<PathBuf> {
    let name = asset(version)?;
    gh_run(&["release", "download", &format!("v{version}"), "--repo", repo, "--pattern", &name, "--pattern", SUMS, "--dir", &dir.display().to_string(), "--clobber"])?;
    let sums = std::fs::read_to_string(dir.join(SUMS)).unwrap_or_default();
    let Some(hex) = listed(&sums, &name) else { fail!("{SUMS} of release v{version} does not list {name}: it is not kept") };
    let file = dir.join(&name);
    verify(&file, &hex)?;
    Ok(file)
}
/// The system's tar: on Windows Windows' own bsdtar (reads .zip), never a GNU tar a shell may put first on PATH.
fn tar() -> PathBuf { if cfg!(windows) { PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())).join("System32").join("tar.exe") } else { PathBuf::from("tar") } }
/// The archive's files, unpacked into `into`.
pub fn unpack(archive: &Path, into: &Path) -> Res<()> {
    std::fs::create_dir_all(into)?;
    let child = Command::new(tar()).arg("-xf").arg(archive).arg("-C").arg(into).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        .map_err(|e| crate::err::Error::new(format!("tar could not start ({e})")))?;
    let ran = crate::proc::wait_with_timeout(child, 120_000)?;
    if ran.status != 0 { fail!("{} could not be unpacked: {}", archive.display(), ran.stderr.trim()); }
    Ok(())
}
/// The program in an unpacked release (at its top or one folder down).
pub fn find_exe(dir: &Path) -> Option<PathBuf> {
    let name = super::layout::exe_name();
    let here = dir.join(name);
    if here.is_file() { return Some(here); }
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).map(|p| p.join(name)).find(|p| p.is_file())
}
/// What a program says for `--version` (`tern-wingman 0.1.0`): its number.
pub fn version_of(exe: &Path) -> Option<String> {
    let child = Command::new(exe).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    let ran = crate::proc::wait_with_timeout(child, 20_000).ok()?;
    (ran.status == 0).then(|| ran.stdout.split_whitespace().nth(1).map(String::from)).flatten()
}
