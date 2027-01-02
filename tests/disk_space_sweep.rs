//! The sweep (crates/flow/src/leftovers/sweep.rs): what tasks that ended left behind goes, and only what is provably
//! the board's: the board's task folders no task has, old build output (what git ignores) in a kept worktree of a done task; never your repos', your home's or a loose folder of /tmp, never
//! one that changed in the last hour; `--dry` only says what would go. It runs when the board opens and once a day; what
//! runs from a folder is stopped before the folder goes.
use crate::common;
use common::*;
use tw_flow::json::json;
use std::path::{Path, PathBuf};
use tw_flow::actions::filing;
use tw_flow::json::*;

fn fill(p: &Path) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, vec![7u8; 1_000_000]).unwrap(); }

#[test]
fn old_build_output_goes_from_a_kept_worktree_of_a_done_task_after_board_old_builds_days_and_only_what_git_ignores() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { ".gitignore": "node_modules/\n/target/\n.next/\n", "docs/target/keep.md": "mine\n" }, "commit": "ignore builds", "note": "Did it." }] }));
    let id = w.add("Builds");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "approval");
    let tree = PathBuf::from(task(&id).s("worktree"));
    std::fs::write(tree.join("unsaved.txt"), "x\n").unwrap();
    for b in ["node_modules/a/i.js", "target/quick/big.bin", "web/.next/cache.bin"] { fill(&tree.join(b)); }
    filing::report(&id, filing::Report { state: "done".into(), ..Default::default() }).unwrap();
    let t = settle(&id);
    assert!(tree.exists() && t.arr("kept").len() == 1, "kept for its unsaved file");
    tw_flow::leftovers::sweep::sweep();
    assert!(tree.join("node_modules").exists(), "not old yet");
    tw_flow::clock::advance(8 * 86_400_000);
    tw_flow::leftovers::sweep::sweep();
    for gone in ["node_modules", "target", "web/.next"] { assert!(!tree.join(gone).exists(), "{gone}"); }
    for kept in ["docs/target/keep.md", "unsaved.txt", ".gitignore"] { assert!(tree.join(kept).exists(), "{kept}"); }
    // 0: never
    fill(&tree.join("node_modules/b.js"));
    tw_flow::store::settings::change::set_value("board.oldBuilds", &json!(0), &tw_flow::store::settings::lookup::Scope::you()).unwrap();
    tw_flow::clock::advance(30 * 86_400_000);
    tw_flow::leftovers::sweep::sweep();
    assert!(tree.join("node_modules/b.js").exists());
}

#[test]
fn the_board_sweeps_when_it_opens_after_an_hour_and_from_the_housekeeping_pass_once_a_day() {
    let _w = bare_world();
    unsafe { std::env::remove_var("TERN_WINGMAN_NO_SWEEP") };
    let sweeps = || tw_flow::runner::JOBS.with(|j| { let n = j.borrow().iter().filter(|(job, _, _)| job == "sweep").count(); j.borrow_mut().clear(); n });
    tw_flow::leftovers::sweep::at_start();
    assert_eq!(sweeps(), 1);
    tw_flow::leftovers::sweep::at_start(); tw_flow::leftovers::sweep::daily();
    assert_eq!(sweeps(), 0);
    tw_flow::clock::advance(2 * 3_600_000);
    tw_flow::leftovers::sweep::daily();
    assert_eq!(sweeps(), 0, "the pass sweeps once a day");
    tw_flow::leftovers::sweep::at_start();
    assert_eq!(sweeps(), 1, "the board opening, an hour on");
    tw_flow::clock::advance(25 * 3_600_000);
    tw_flow::leftovers::sweep::daily();
    assert_eq!(sweeps(), 1);
    assert_eq!(tw_flow::jobs::run_job("sweep", "-", &[]), 0);
    assert!(tw_flow::store::files::data_dir().join("sweep.json").exists());
    unsafe { std::env::set_var("TERN_WINGMAN_NO_SWEEP", "1") };
}

#[test]
fn real_programs_what_runs_from_a_task_s_temporary_folder_is_stopped_before_the_folder_goes() {
    let w = world();
    let id = w.add("Server");
    let t = task(&id);
    let tmp = tw_flow::temp::made(&t);
    std::fs::create_dir_all(tmp.join("preview")).unwrap();
    let mut server = crate::common::sleeper(60).current_dir(tmp.join("preview")).spawn().unwrap();
    assert_eq!(tw_flow::leftovers::procs::in_folder(&tmp), vec![server.id() as i32]);
    assert!(tw_flow::leftovers::procs::in_folder(&w.root).is_empty());
    tw_flow::leftovers::free(&t);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while server.try_wait().unwrap().is_none() && std::time::Instant::now() < until { std::thread::sleep(std::time::Duration::from_millis(50)); }
    assert!(server.try_wait().unwrap().is_some(), "stopped");
    assert!(!tmp.exists());
}
