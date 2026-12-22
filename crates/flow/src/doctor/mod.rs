//! `tern-wingman doctor`: the health check, one file here per area. Each area hands back what it found: a fact that is fine,
//! or a problem in one plain line with what to do. The areas are asked at the same time, so the check takes as long as its
//! slowest one; it exits 1 when there is a problem. It removes nothing and changes none of the board's tasks (it makes its own data folder and refreshes the version cache there), and never another
//! installation's (herdr-wingman's home and worktrees are never read).
//!
//! - `home`: this program, its home folder, and the worktrees of the tasks at work.
//! - `tern`: Tern's command, its daemon, and on Windows which of its two daemons (normal, elevated) this shell reaches.
//! - `plugin`: the package in Tern's plugins folder against this program (files, wire protocol, binary, home), and its load.
//! - `agents`, `settings`: omp, and what the settings name.
//! - `shell`, `disk`, `queue`: the shell for a repo's commands, free space, and messages that wait for a coordinator.
//! - `stale`: what the board owns that nothing uses: worktrees, warm builds, a dead serve's record.
pub mod agents;
pub mod disk;
pub mod home;
pub mod plugin;
pub mod queue;
pub mod settings;
pub mod shell;
pub mod stale;
pub mod tern;

/// One thing the check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found { pub problem: bool, pub what: String, pub fix: String }
impl Found {
    pub fn ok(what: impl Into<String>) -> Self { Found { problem: false, what: what.into(), fix: String::new() } }
    pub fn bad(what: impl Into<String>, fix: impl Into<String>) -> Self { Found { problem: true, what: what.into(), fix: fix.into() } }
}
pub fn problems(all: &[Found]) -> usize { all.iter().filter(|f| f.problem).count() }
/// As the terminal shows it: a mark and a line each, what to do under a problem, and the count at the end.
pub fn say(all: &[Found]) -> String {
    let mut out: Vec<String> = vec![];
    for f in all {
        out.push(format!("{} {}", if f.problem { "✗" } else { "✓" }, f.what));
        if f.problem && !f.fix.is_empty() { out.push(format!("  → {}", f.fix)); }
    }
    out.push(match problems(all) { 0 => "No problems.".into(), 1 => "1 problem.".into(), n => format!("{n} problems.") });
    out.join("\n")
}
/// Everything on this machine, as it is now. `package`: the plugin files this program writes (name, text).
pub fn run(package: &[(&str, &str)]) -> Vec<Found> {
    let now = crate::clock::now();
    let session = crate::tern::cli::current_session();
    std::thread::scope(|s| {
        // herdr-wingman's home is never read or written: said, and the areas that would use it are not asked.
        let here = home::here();
        if home::foreign(&here) {
            let mut all = home::check(&here);
            all.extend(tern::check(&tern::ask()));
            return all;
        }
        let tern = s.spawn(tern::ask);
        let progs = s.spawn(|| agents::named().into_iter().map(|(k, by)| std::thread::spawn(move || agents::ask(&k, by))).collect::<Vec<_>>().into_iter().filter_map(|h| h.join().ok()).collect::<Vec<_>>());
        let set = s.spawn(settings::check);
        let disks = s.spawn(disk::ask);
        let left = s.spawn(|| stale::ask(&stale::cache_dir()));
        let trees = s.spawn(home::ask);
        let tern = tern.join().unwrap_or_else(|_| tern::Tern::default());
        let pkg = tern.plugin_dir.as_deref().and_then(plugin::find);
        let mut all = home::check(&here);
        all.extend(tern::check(&tern));
        if tern.version.is_ok() {
            all.extend(plugin::check(pkg.as_ref(), &tern.plugins, tern.plugin_dir.as_deref(), &plugin::expected(package), crate::tern::relay::available()));
        }
        all.extend(agents::check(&progs.join().unwrap_or_default()));
        all.extend(shell::check());
        all.extend(set.join().unwrap_or_default());
        all.extend(home::check_trees(&trees.join().unwrap_or_default()));
        all.extend(disk::check(&disks.join().unwrap_or_default()));
        all.extend(stale::check(&left.join().unwrap_or_default()));
        all.extend(queue::check(&queue::ask(&session, now), now));
        all
    })
}
/// The command: prints what `run` found, and says whether there was a problem (the exit code).
pub fn doctor_main(package: &[(&str, &str)]) -> i32 {
    let all = run(package);
    println!("{}", say(&all));
    if problems(&all) > 0 { 1 } else { 0 }
}
