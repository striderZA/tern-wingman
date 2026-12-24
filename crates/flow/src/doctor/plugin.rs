//! The plugin package in Tern, for `doctor`: where Tern keeps it (copied into its plugins folder, or linked by a `.path`
//! file), that it is the package this program writes (the plugin and the program are one version), that its host half
//! speaks this program's wire protocol, that `binary.txt` names a program that is there and is this one, that `home.txt`
//! names this program's own home, and that Tern has loaded it and its `serve` runs.
use super::Found;
use crate::json::*;
use crate::store::marks::tilde;
use std::path::{Path, PathBuf};

/// The manifest's id.
pub const ID: &str = "wingman";
/// The files the package is: written by `tern-wingman plugin write`, read back here.
pub const FILES: [&str; 5] = ["plugin.toml", "host.luau", "window.luau", "sidebar.luau", "sidebar.css"];
/// A package found on disk: its folder, whether it is linked, and each file's text (None: missing).
#[derive(Clone, Debug)]
pub struct Package { pub dir: PathBuf, pub linked: bool, pub files: Vec<(String, Option<String>)> }
impl Package { pub fn file(&self, name: &str) -> Option<&str> { self.files.iter().find(|(n, _)| n == name).and_then(|(_, t)| t.as_deref()) } }
/// What this program would write: the package's files, the program that runs it, the home it keeps, and the wire protocol.
pub struct Expected { pub files: Vec<(String, String)>, pub binary: PathBuf, pub home: PathBuf, pub protocol: u32 }
pub fn expected(files: &[(&str, &str)]) -> Expected {
    Expected { files: files.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect(), binary: crate::store::files::bin(), home: crate::store::files::absolute(&crate::store::files::home_dir()), protocol: crate::tern::wire::PROTOCOL }
}
fn read(dir: &Path) -> Vec<(String, Option<String>)> {
    FILES.iter().chain(["binary.txt", "home.txt"].iter()).map(|n| (n.to_string(), std::fs::read_to_string(dir.join(n)).ok())).collect()
}
fn is_ours(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("plugin.toml")).is_ok_and(|t| t.lines().any(|l| l.split('#').next().unwrap_or("").replace(' ', "") == format!("id=\"{ID}\"")))
}
/// The package in Tern's plugins folder: a folder whose manifest has our id, or a `.path` file naming one.
pub fn find(plugins: &Path) -> Option<Package> {
    for e in std::fs::read_dir(plugins).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() && is_ours(&p) { return Some(Package { files: read(&p), dir: p, linked: false }); }
        if p.extension().is_some_and(|x| x == "path") {
            let target = PathBuf::from(std::fs::read_to_string(&p).unwrap_or_default().trim());
            if is_ours(&target) { return Some(Package { files: read(&target), dir: target, linked: true }); }
        }
    }
    None
}
fn real(p: &Path) -> PathBuf { crate::sys::plain_path(crate::sys::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())) }
/// Whether two spellings name one folder: the same path, or the same one once resolved (and, on Windows, ignoring case).
fn same_folder(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| { let s = real(p).display().to_string().replace('/', "\\"); if cfg!(windows) { s.to_lowercase() } else { s } };
    a == b || n(a) == n(b)
}
/// The number after `local PROTOCOL =` in a host half.
pub fn protocol_in(host: &str) -> Option<u32> {
    host.lines().find_map(|l| l.trim().strip_prefix("local PROTOCOL").and_then(|r| r.trim().strip_prefix('=')).and_then(|r| r.trim().parse().ok()))
}
fn rewrite(pkg: Option<&Package>, plugins: Option<&Path>) -> String {
    let target = pkg.map(|p| p.dir.clone()).or_else(|| plugins.map(|d| d.join(ID))).map(|p| p.display().to_string()).unwrap_or_else(|| "<folder>".into());
    format!("Run: tern-wingman plugin write \"{target}\" && tern plugin reload {ID}")
}
/// `listed`: Tern's catalog (None: it gave none, said by the Tern check). `serving`: a `serve` of this home is up.
pub fn check(pkg: Option<&Package>, listed: &Result<Vec<Value>, String>, plugins: Option<&Path>, want: &Expected, serving: bool) -> Vec<Found> {
    let mut out = vec![];
    let entry = listed.as_ref().ok().and_then(|l| l.iter().find(|p| p.s("id") == ID));
    let Some(pkg) = pkg else {
        out.push(Found::bad(format!("The {ID} plugin is not in Tern's plugins folder{}", plugins.map(|p| format!(" ({})", tilde(&p.display().to_string()))).unwrap_or_default()),
            format!("Write it where Tern looks and load it: tern-wingman plugin write \"{}\" && tern plugin reload {ID}", plugins.map(|p| p.join(ID).display().to_string()).unwrap_or_else(|| "<plugins folder>/wingman".into()))));
        return out;
    };
    let from = if pkg.linked { format!("linked from {}", tilde(&pkg.dir.display().to_string())) } else { format!("installed in {}", tilde(&pkg.dir.display().to_string())) };
    let missing: Vec<&str> = pkg.files.iter().filter(|(_, t)| t.is_none()).map(|(n, _)| n.as_str()).collect();
    if !missing.is_empty() { out.push(Found::bad(format!("The plugin, {from}, lacks {}", missing.join(", ")), rewrite(Some(pkg), plugins))); return out; }
    let differs: Vec<&str> = want.files.iter().filter(|(n, t)| pkg.file(n) != Some(t.as_str())).map(|(n, _)| n.as_str()).collect();
    let mut sound = true;
    if let Some(p) = pkg.file("host.luau").and_then(protocol_in).filter(|p| *p != want.protocol) {
        sound = false;
        out.push(Found::bad(format!("The plugin's host half speaks wire protocol {p}, this program speaks {}: they cannot talk", want.protocol), rewrite(Some(pkg), plugins)));
    } else if !differs.is_empty() {
        sound = false;
        out.push(Found::bad(format!("The plugin, {from}, is not the package this tern-wingman {} writes ({} differ{})", crate::store::files::VERSION, differs.join(", "), if differs.len() == 1 { "s" } else { "" }), rewrite(Some(pkg), plugins)));
    }
    let named = PathBuf::from(pkg.file("binary.txt").unwrap_or("").trim());
    if !crate::sys::is_program(&named) {
        sound = false;
        out.push(Found::bad(format!("binary.txt names {}, which is not a program that is there", tilde(&named.display().to_string())), rewrite(Some(pkg), plugins)));
    } else if real(&named) != real(&want.binary) {
        sound = false;
        out.push(Found::bad(format!("The plugin runs {}, not this program ({})", tilde(&named.display().to_string()), tilde(&want.binary.display().to_string())), format!("If this one is meant, run: {}", rewrite(Some(pkg), plugins))));
    }
    let home = PathBuf::from(pkg.file("home.txt").unwrap_or("").trim());
    if !same_folder(&home, &want.home) {
        sound = false;
        out.push(Found::bad(format!("The plugin keeps the board's data in {}, this program in {}", tilde(&home.display().to_string()), tilde(&want.home.display().to_string())), rewrite(Some(pkg), plugins)));
    }
    match entry {
        None if listed.is_ok() => { sound = false; out.push(Found::bad(format!("Tern has not loaded the {ID} plugin, {from}"), format!("Run: tern plugin reload {ID}"))); }
        Some(p) if p.s("status") != "ready" => { sound = false; out.push(Found::bad(format!("Tern lists the {ID} plugin as {}", if p.t("status").is_empty() { "not ready".into() } else { p.t("status") }), format!("Read what it says: tern plugin list; then run: {}", rewrite(Some(pkg), plugins)))); }
        _ => {}
    }
    if sound && entry.is_some() {
        out.push(Found::ok(format!("The {ID} plugin {} is ready in Tern, {from}", entry.map(|e| e.t("version")).unwrap_or_default())));
        if !serving { out.push(Found::bad("The plugin is ready, but no tern-wingman serve of this home runs: the board shows nothing", format!("Run: tern plugin reload {ID}  (open the board block in a Tern window if that does not start it)"))); }
    } else if sound { out.push(Found::ok(format!("The {ID} plugin is {from}, and is this program's package"))); }
    out
}
