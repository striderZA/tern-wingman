//! `tern-wingman doctor`: what each area finds, each problem one line with what to do, the count at the end. Tern's command,
//! its two daemons and the elevation of the shell, the plugin package against this program, the home, omp, the disks, the
//! shell for a repo's commands and the messages that wait. The check changes nothing.
use crate::common;
use common::*;
use std::path::{Path, PathBuf};
use tw_flow::doctor::{agents, disk, home, plugin, problems, queue, say, tern, Found};
use tw_flow::json::*;
use tw_flow::store::tasks::{update, Change};

fn bad(f: &[Found]) -> Vec<String> { f.iter().filter(|f| f.problem).map(|f| format!("{} → {}", f.what, f.fix)).collect() }
fn program_file(p: &Path) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, "#!/bin/sh\n").unwrap(); tw_flow::sys::set_mode(p, 0o755).unwrap(); }

#[test]
fn each_problem_is_one_line_with_what_to_do_and_the_count_ends_it() {
    let all = vec![Found::ok("tern 0.9.60"), Found::bad("omp is not installed here (worker.agent)", "Install omp.")];
    assert_eq!(say(&all), "✓ tern 0.9.60\n✗ omp is not installed here (worker.agent)\n  → Install omp.\n1 problem.");
    assert_eq!(problems(&all), 1);
    assert!(say(&[Found::ok("fine")]).ends_with("No problems."));
}

// ---- Tern: the command and its version ----

fn tern_ok() -> tern::Tern { tern::Tern { version: Ok(tern::MIN_TERN.into()), sessions: Ok(1), ..Default::default() } }
#[test]
fn tern_must_run_and_be_new_enough() {
    assert_eq!(tern::version_in("tern 0.9.60 (ce4a63c)"), Some("0.9.60".into()));
    assert_eq!(tern::version_in("tern 0.1.0 · Development build"), Some("0.1.0".into()));
    assert_eq!(tern::version_in("nothing here"), None);
    let none = tern::Tern { version: Err("the Tern command line could not start: not found".into()), ..Default::default() };
    let f = tern::check(&none);
    assert_eq!(f.len(), 1);
    assert!(f[0].problem && f[0].what.starts_with("Tern does not run from here: the Tern command line could not start") && f[0].fix.contains("TERN_WINGMAN_TERN"), "{:?}", f[0]);
    let old = tern::Tern { version: Ok("0.9.10".into()), ..tern_ok() };
    assert_eq!(bad(&tern::check(&old)), ["tern 0.9.10 is older than 0.9.60, the oldest the board was checked on → Update Tern, then restart it: tern restart"]);
    assert_eq!(tern::check(&tern_ok()).iter().map(|f| f.what.as_str()).collect::<Vec<_>>(), ["tern 0.9.60", "Tern's daemon answers, with 1 session"]);
    let down = tern::Tern { sessions: Err("no daemon".into()), ..tern_ok() };
    assert!(bad(&tern::check(&down))[0].starts_with("Tern's daemon does not answer: no daemon → Open a Tern window"));
}

fn windows(elevated: bool, normal: bool, admin: bool) -> tern::Tern { tern::Tern { level: tern::Level { windows: true, elevated, normal: Some(normal), admin: Some(admin) }, ..tern_ok() } }
#[test]
fn a_shell_reaches_the_daemon_of_its_own_elevation() {
    // Normal shell, both daemons: said as fine, with what a second daemon means for the board.
    let f = tern::check(&windows(false, true, true));
    assert!(f.iter().any(|f| f.what == "This shell is normal: `tern` from it reaches Tern's normal daemon"), "{f:?}");
    assert!(f.iter().any(|f| !f.problem && f.what.starts_with("A normal and an elevated Tern daemon both run")), "{f:?}");
    assert!(bad(&f).is_empty(), "{f:?}");
    // The window is elevated and this shell is not: its daemon is the other one.
    let f = bad(&tern::check(&windows(false, false, true)));
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].starts_with("Tern's normal daemon is not running, but its elevated one is") && f[0].ends_with("from an elevated shell: the board runs at the level of your Tern window's daemon"), "{f:?}");
    // And the other way round.
    let f = bad(&tern::check(&windows(true, true, false)));
    assert!(f[0].starts_with("Tern's elevated daemon is not running, but its normal one is") && f[0].contains("from a normal shell"), "{f:?}");
    // Only the elevated daemon, from an elevated shell: nothing to say but who is who.
    let f = tern::check(&windows(true, false, true));
    assert!(bad(&f).is_empty() && f.iter().any(|f| f.what.starts_with("This shell is elevated")), "{f:?}");
    // Off Windows there is one daemon: no elevation line.
    assert!(!tern::check(&tern_ok()).iter().any(|f| f.what.starts_with("This shell is")));
}

// ---- the plugin package ----

const TOML: &str = "schema = 1\nid = \"wingman\"\nname = \"Tern Wingman\"\nversion = \"0.1.0\"\n";
const HOST: &str = "local PROTOCOL = 1\n-- host\n";
struct Setup { plugins: PathBuf, dir: PathBuf, want: plugin::Expected, binary: PathBuf, home: PathBuf }
/// A plugins folder with the package as this program writes it, its program there, and what `doctor` expects.
fn setup(w: &World) -> Setup {
    let plugins = w.base.join("plugins");
    let dir = plugins.join("wingman");
    let binary = w.base.join("bin").join(format!("tern-wingman{}", std::env::consts::EXE_SUFFIX));
    program_file(&binary);
    let home = w.base.join("tw-home");
    std::fs::create_dir_all(&dir).unwrap();
    let want = plugin::Expected { files: vec![("plugin.toml".into(), TOML.into()), ("host.luau".into(), HOST.into()), ("window.luau".into(), "-- window\n".into())], binary: binary.clone(), home: home.clone(), protocol: 1 };
    for (n, t) in &want.files { std::fs::write(dir.join(n), t).unwrap(); }
    std::fs::write(dir.join("binary.txt"), binary.display().to_string()).unwrap();
    std::fs::write(dir.join("home.txt"), home.display().to_string()).unwrap();
    Setup { plugins, dir, want, binary, home }
}
fn ready(version: &str, status: &str) -> Result<Vec<Value>, String> { Ok(vec![json!({ "id": "wingman", "version": version, "status": status })]) }
fn check(s: &Setup, listed: &Result<Vec<Value>, String>, serving: bool) -> Vec<Found> {
    plugin::check(plugin::find(&s.plugins).as_ref(), listed, Some(&s.plugins), &s.want, serving)
}

#[test]
fn the_plugin_must_be_this_programs_package_and_loaded_by_tern() {
    let w = world();
    let s = setup(&w);
    let f = check(&s, &ready("0.1.0", "ready"), true);
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(!f[0].problem && f[0].what.starts_with("The wingman plugin 0.1.0 is ready in Tern, installed in "), "{:?}", f[0]);
    // Ready, but no serve of this home runs.
    assert!(bad(&check(&s, &ready("0.1.0", "ready"), false))[0].starts_with("The plugin is ready, but no tern-wingman serve of this home runs"));
    // Tern has not loaded it, or loaded it and it failed.
    let f = bad(&check(&s, &Ok(vec![]), true));
    assert!(f[0].starts_with("Tern has not loaded the wingman plugin, installed in ") && f[0].ends_with("→ Run: tern plugin reload wingman"), "{f:?}");
    let f = bad(&check(&s, &ready("0.1.0", "failed: boom"), true));
    assert!(f[0].starts_with("Tern lists the wingman plugin as failed: boom → Read what it says: tern plugin list"), "{f:?}");
    // Not asked of Tern at all: the package alone is judged.
    assert!(check(&s, &Err("no".into()), true).iter().all(|f| !f.problem));
}

#[test]
fn a_package_not_in_tern_s_folder_is_said_with_how_to_put_it_there() {
    let w = world();
    let s = setup(&w);
    std::fs::remove_dir_all(&s.dir).unwrap();
    let f = bad(&check(&s, &Ok(vec![]), false));
    assert_eq!(f.len(), 1);
    assert!(f[0].starts_with("The wingman plugin is not in Tern's plugins folder") && f[0].contains("tern-wingman plugin write") && f[0].contains("tern plugin reload wingman"), "{f:?}");
    // No folder known at all.
    let none = plugin::check(None, &Ok(vec![]), None, &s.want, false);
    assert!(none[0].problem && none[0].fix.contains("<plugins folder>/wingman"));
}

#[test]
fn a_linked_package_is_found_by_its_path_file_and_written_where_it_is() {
    let w = world();
    let s = setup(&w);
    let linked = w.base.join("checkout/plugin");
    std::fs::create_dir_all(linked.parent().unwrap()).unwrap();
    std::fs::rename(&s.dir, &linked).unwrap();
    std::fs::write(s.plugins.join("wingman.path"), linked.display().to_string()).unwrap();
    let found = plugin::find(&s.plugins).unwrap();
    assert!(found.linked && found.dir == linked);
    std::fs::write(linked.join("host.luau"), "local PROTOCOL = 1\n-- old\n").unwrap();
    let f = bad(&check(&s, &ready("0.1.0", "ready"), true));
    assert!(f[0].contains("linked from") && f[0].contains("host.luau differs") && f[0].ends_with(&format!("tern-wingman plugin write \"{}\" && tern plugin reload wingman", linked.display())), "{f:?}");
    // A folder with another id is not ours.
    std::fs::write(linked.join("plugin.toml"), "schema = 1\nid = \"other\"\n").unwrap();
    assert!(plugin::find(&s.plugins).is_none());
}

#[test]
fn a_protocol_a_program_a_home_or_a_file_that_disagrees_is_a_problem() {
    let w = world();
    let s = setup(&w);
    // The host half speaks another wire protocol: said first, once.
    std::fs::write(s.dir.join("host.luau"), "local PROTOCOL = 2\n").unwrap();
    let f = bad(&check(&s, &ready("0.1.0", "ready"), true));
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].starts_with("The plugin's host half speaks wire protocol 2, this program speaks 1: they cannot talk"), "{f:?}");
    assert_eq!(plugin::protocol_in("  local PROTOCOL = 7  \n"), Some(7));
    std::fs::write(s.dir.join("host.luau"), HOST).unwrap();
    // A file missing.
    std::fs::remove_file(s.dir.join("window.luau")).unwrap();
    assert!(bad(&check(&s, &ready("0.1.0", "ready"), true))[0].contains("lacks window.luau"));
    std::fs::write(s.dir.join("window.luau"), "-- window\n").unwrap();
    // binary.txt names a program that is gone.
    std::fs::write(s.dir.join("binary.txt"), w.base.join("gone/tern-wingman").display().to_string()).unwrap();
    assert!(bad(&check(&s, &ready("0.1.0", "ready"), true))[0].contains("which is not a program that is there"));
    // ... or another program than this one.
    let other = w.base.join(format!("elsewhere/tern-wingman{}", std::env::consts::EXE_SUFFIX));
    program_file(&other);
    std::fs::write(s.dir.join("binary.txt"), other.display().to_string()).unwrap();
    let f = bad(&check(&s, &ready("0.1.0", "ready"), true));
    assert!(f[0].starts_with("The plugin runs ") && f[0].contains("not this program"), "{f:?}");
    std::fs::write(s.dir.join("binary.txt"), s.binary.display().to_string()).unwrap();
    // The home it keeps is another folder than this program's.
    std::fs::write(s.dir.join("home.txt"), w.base.join("elsewhere-home").display().to_string()).unwrap();
    let f = bad(&check(&s, &ready("0.1.0", "ready"), true));
    assert!(f[0].starts_with("The plugin keeps the board's data in ") && f[0].contains("this program in"), "{f:?}");
    std::fs::write(s.dir.join("home.txt"), s.home.display().to_string()).unwrap();
    assert!(bad(&check(&s, &ready("0.1.0", "ready"), true)).is_empty());
}

// ---- the home and the worktrees ----

#[test]
fn the_home_must_be_tern_wingman_s_own_and_writable() {
    let w = world();
    let mut h = home::here();
    assert!(h.writable, "the test world's data folder can be written");
    assert_eq!(bad(&home::check(&h)), Vec::<String>::new());
    assert!(home::check(&h)[0].what.starts_with(&format!("tern-wingman {}: ", tw_flow::store::files::VERSION)));
    // herdr-wingman's home, by the variable or by the default somebody copied.
    h.home = w.base.join(".herdr-wingman");
    h.data = h.home.join("data");
    let f = bad(&home::check(&h));
    assert!(f[0].contains("is herdr-wingman's: Tern Wingman keeps its own state apart from it") && f[0].contains("TERN_WINGMAN_HOME"), "{f:?}");
    assert!(home::is_herdr_wingman(Path::new("/home/me/.herdr-wingman/data")) && !home::is_herdr_wingman(Path::new("/home/me/.tern-wingman/data")));
    h.home = w.base.join("tw");
    h.data = h.home.join("data");
    h.writable = false;
    assert!(bad(&home::check(&h))[0].contains("cannot be written to"));
}

#[test]
fn a_task_at_work_must_have_its_worktree_and_nothing_is_changed() {
    let w = world();
    let id = w.add("one");
    assert!(home::check_trees(&home::ask()).iter().all(|f| !f.problem));
    let gone = w.base.join("wt/gone");
    update(&id, |t| { t.put("stage", "progress"); t.put("worktree", gone.display().to_string()); Ok(Change::Write) }).unwrap();
    let broken = home::ask();
    assert_eq!(broken, [home::Broken { id: short(&id), path: gone.clone(), gone: true }]);
    let f = home::check_trees(&broken);
    assert!(f[0].problem && f[0].what == format!("The worktree of {} is gone: {}", short(&id), gone.display()) && f[0].fix.contains("tern-wingman details"), "{:?}", f[0]);
    assert!(!gone.exists(), "nothing was made");
    // A folder that is not a worktree: left alone, said so.
    let plain = w.base.join("wt/plain");
    std::fs::create_dir_all(&plain).unwrap();
    update(&id, |t| { t.put("worktree", plain.display().to_string()); Ok(Change::Write) }).unwrap();
    let f = home::check_trees(&home::ask());
    assert!(f[0].what.contains("is not a git worktree any more") && plain.exists(), "{f:?}");
    // A task that is done keeps no claim on its worktree: leftovers say it, this does not.
    update(&id, |t| { t.put("stage", "done"); Ok(Change::Write) }).unwrap();
    assert!(home::ask().is_empty());
}

// ---- omp ----

#[test]
fn omp_must_be_installed_and_new_enough() {
    let _w = world();
    use agents::Sign;
    let p = |found: bool, v: &str, late: bool| agents::Prog { kind: "omp".into(), named_by: vec!["worker.agent".into()], found, version: v.into(), late, sign: Sign::Unknown };
    assert_eq!(agents::check(&[p(true, "19.7.1", false)]), [Found::ok("omp 19.7.1 (worker.agent)")]);
    assert_eq!(bad(&agents::check(&[p(false, "", false)])), ["omp is not installed here (worker.agent) → Install omp, or choose another program: tern-wingman set worker.agent <program>"]);
    assert!(bad(&agents::check(&[p(true, "19.0.0", false)]))[0].starts_with("omp 19.0.0 is older than 19.7.1"));
    assert!(bad(&agents::check(&[p(true, "", true)]))[0].starts_with("omp did not say its version in time: `omp --version` hangs (worker.agent)"));
    // The settings that name it, once each, and `none` is no program.
    let named = agents::named();
    assert_eq!(named.iter().filter(|(k, _)| k == "omp").count(), 1, "{named:?}");
    assert!(!named.iter().any(|(k, _)| k == "none" || k.is_empty()));
}

#[test]
fn a_version_command_that_hangs_is_said_from_what_the_last_ask_found() {
    let _w = world();
    let f = tw_flow::store::files::data_dir().join("versions.json");
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
    v["omp"] = json!({ "v": "", "at": tw_flow::clock::now(), "found": true, "late": true });
    std::fs::write(&f, v.to_string()).unwrap();
    let p = agents::ask("omp", vec!["worker.agent".into()]);
    assert!(p.found && p.late && p.sign == agents::Sign::Unknown, "{p:?}");
}

// ---- disk, shell, coordinator queue ----

#[test]
fn a_disk_low_on_space_is_a_problem() {
    let _w = world();
    let gb = 1_000_000_000u64;
    let d = |free: u64| disk::Disk { mount: "/".into(), free, total: 100 * gb, holds: vec!["the board's data".into(), "worktrees".into()], waiting: vec![] };
    assert_eq!(disk::check(&[d(16 * gb)]), [Found::ok("16 GB free of 100 GB on / (the board's data, worktrees)")]);
    assert!(bad(&disk::check(&[d(3_200_000_000)]))[0].starts_with("Only 3.2 GB free on /, which holds the board's data, worktrees: new tasks may fail at their setup → Free some space"));
    assert_eq!(disk::gb(640_000_000), "640 MB");
    let all = disk::ask();
    assert!(all.iter().any(|d| d.holds.iter().any(|h| h == "the board's data") && d.total > 0), "{all:?}");
}

#[test]
fn the_shell_that_runs_a_repo_s_commands_is_named_or_its_absence_is_a_problem() {
    let ok = tw_flow::doctor::shell::found(Some(Path::new("/usr/bin/sh")));
    assert!(!ok.problem && ok.what.contains("/usr/bin/sh"), "{}", ok.what);
    let bad = tw_flow::doctor::shell::found(None);
    assert!(bad.problem && bad.fix.contains("Git for Windows"), "{}", bad.fix);
}

#[test]
fn a_message_that_waited_a_while_for_a_coordinator_is_named() {
    let w = world();
    let now = tw_flow::clock::now();
    assert!(queue::ask(&w.socket, now).is_empty());
    tw_flow::coordinator::state::change(tw_flow::coordinator::co::Co::top(&w.socket), |c| { c.put("queue", json!([{ "at": now - 3 * 60_000, "said": "hello" }, { "at": now - 1000, "said": "just now" }])); true }).unwrap();
    let found = queue::check(&queue::ask(&w.socket, now), now);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].what, "1 message waits in the Coordinator's queue, not delivered (the oldest sent 3 minutes ago)");
    assert!(found[0].fix.contains("Open the board in Tern"));
}

// ---- the whole check ----

#[test]
fn the_whole_check_runs_without_a_tern_and_never_runs_the_real_one() {
    let w = world();
    unsafe { std::env::remove_var("TERN_WINGMAN_TERN") };
    // Under the test world the real `tern` is refused: Tern "does not run", the rest is still asked, and nothing is changed.
    let before = std::fs::read_dir(&w.base).unwrap().count();
    let all = tw_flow::doctor::run(&[("plugin.toml", TOML)]);
    assert_eq!(all.iter().filter(|f| f.what.starts_with("Tern does not run from here")).count(), 1, "{all:?}");
    assert!(!all.iter().any(|f| f.what.contains("plugin")), "no plugin judged without Tern: {all:?}");
    assert!(all.iter().any(|f| f.what.starts_with("omp ")), "{all:?}");
    assert!(all.iter().any(|f| f.what.starts_with("Home ")), "{all:?}");
    assert_eq!(std::fs::read_dir(&w.base).unwrap().count(), before);
    assert!(problems(&all) >= 1 && say(&all).contains(" problem"), "{}", say(&all));
}

fn walk(d: &Path) -> Vec<PathBuf> {
    let mut out = vec![d.to_path_buf()];
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() { if e.path().is_dir() { out.extend(walk(&e.path())); } else { out.push(e.path()); } }
    out
}

#[test]
fn another_installation_s_home_is_said_and_never_touched() {
    let w = world();
    let fake = w.base.join("fake/.herdr-wingman");
    let data = fake.join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("versions.json"), "{\"claude\":{\"v\":\"sentinel\"}}").unwrap();
    std::fs::write(data.join("serve.json"), "{\"pid\":4000000000}").unwrap();
    let before: Vec<_> = walk(&fake).into_iter().map(|p| { let c = std::fs::read(&p).unwrap_or_default(); (p, c) }).collect();
    let (h, d, t) = (std::env::var("TERN_WINGMAN_HOME"), std::env::var("TERN_WINGMAN_DATA_DIR"), std::env::var("TERN_WINGMAN_TERN"));
    unsafe { std::env::set_var("TERN_WINGMAN_HOME", &fake); std::env::set_var("TERN_WINGMAN_DATA_DIR", &data); std::env::remove_var("TERN_WINGMAN_TERN"); }
    let all = tw_flow::doctor::run(&[("plugin.toml", TOML)]);
    unsafe {
        for (k, v) in [("TERN_WINGMAN_HOME", h), ("TERN_WINGMAN_DATA_DIR", d), ("TERN_WINGMAN_TERN", t)] { match v { Ok(v) => std::env::set_var(k, v), Err(_) => std::env::remove_var(k) } }
    }
    assert!(all.iter().any(|f| f.problem && f.what.contains("is herdr-wingman's")), "{all:?}");
    assert!(!all.iter().any(|f| f.what.contains("serve.json") || f.what.starts_with("omp ")), "its home was read: {all:?}");
    let after: Vec<_> = walk(&fake).into_iter().map(|p| { let c = std::fs::read(&p).unwrap_or_default(); (p, c) }).collect();
    assert_eq!(before, after);
}
