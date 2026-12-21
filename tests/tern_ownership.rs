//! What the board owns and so may touch: git worktrees only below `<home>/worktrees`, and an agent only through its own
//! launch. The launcher's exec runs what the board wrote, once, and a restore by Tern is the same agent returning: the
//! session must be the launch's own, and a fork is nobody's.
use crate::common::*;
use tw_core::tern::launch::{command_line, Spec};
use tw_flow::delegate::worktree::{add_worktree, owned, remove_worktree};
use tw_flow::exec::{plan, Plan};

#[test]
fn worktrees_are_made_and_removed_only_below_the_homes_worktree_folder() {
    let w = world();
    let home = tw_flow::store::files::home_dir();
    let mine = home.join("worktrees").join("proj").join("1-work");
    assert!(owned(&mine));
    assert!(!owned(&home.join("worktrees")), "the folder itself is not a worktree");
    assert!(!owned(&home.join("worktrees").join("..").join("elsewhere")), "no way out by `..`");
    assert!(!owned(&w.root) && !owned(&w.base.join("other")));
    // Made and removed where it is the board's.
    add_worktree(&w.root, &mine, "tw/1-work", "HEAD").unwrap();
    assert!(mine.join("a.txt").exists());
    remove_worktree(&w.root, &mine).unwrap();
    assert!(!mine.exists());
    // Yours, or another tool's, is neither made over nor removed, whatever a task's record says.
    let yours = w.base.join("yours");
    git(&w.root, &["worktree", "add", "-q", "-b", "yours", &yours.display().to_string()]);
    assert!(remove_worktree(&w.root, &yours).unwrap_err().msg.contains("not under"));
    assert!(yours.join("a.txt").exists(), "still there");
    assert!(add_worktree(&w.root, &w.base.join("elsewhere"), "tw/2-x", "HEAD").is_err());
    assert!(!w.base.join("elsewhere").exists());
}
fn spec(session: &str) -> Spec { Spec { name: "tw-a-1".into(), program: "omp".into(), args: ["--session-id", session, "--auto-approve", "-e", "hook.ts"].map(String::from).to_vec(), env: vec![], cwd: String::new(), session: session.into() } }
fn args(a: &[&str]) -> Vec<String> { a.iter().map(|s| s.to_string()).collect() }

#[test]
fn exec_runs_the_launch_as_written_and_a_restore_keeps_the_task_while_dropping_the_old_session_flag() {
    let s = spec("s-1");
    assert_eq!(plan(&s, &[]).unwrap(), Plan { program: "omp".into(), args: s.args.clone(), relink: false });
    let back = plan(&s, &args(&["--resume", "C:/omp/sessions/2026_s-1.jsonl"])).unwrap();
    assert!(back.relink);
    assert_eq!(back.args, ["--auto-approve", "-e", "hook.ts", "--resume", "C:/omp/sessions/2026_s-1.jsonl"], "one session flag, never both");
}
#[test]
fn a_restore_of_another_session_or_a_fork_starts_nothing() {
    let _w = world();
    let s = spec("s-1");
    let other = plan(&s, &args(&["--resume", "C:/omp/sessions/2026_s-2.jsonl"])).unwrap_err();
    assert!(other.contains("not session s-1") && other.contains("nothing was started"), "{other}");
    assert!(plan(&s, &args(&["--fork", "C:/omp/sessions/2026_s-1.jsonl"])).unwrap_err().contains("fork"));
    assert!(plan(&spec(""), &args(&["--resume", "x"])).is_err(), "a launch that named no session restores none");
    assert_eq!(tw_flow::exec::exec_main("no-such-launch", &[]), 2, "only a launch the board wrote runs");
    assert_eq!(tw_flow::exec::exec_main("../escape", &[]), 2);
}
#[test]
fn the_launch_line_quotes_what_a_shell_would_split() {
    let plain = command_line(&args(&["C:/bin/tern-wingman.exe", "exec", "tw-a-1"]));
    assert_eq!(plain, "C:/bin/tern-wingman.exe exec tw-a-1");
    let spaced = command_line(&args(&["C:/Program Files/tw/tern-wingman.exe", "exec", "tw-a-1"]));
    assert!(spaced.contains("'C:/Program Files/tw/tern-wingman.exe'") && spaced.ends_with(" exec tw-a-1"), "{spaced}");
    if cfg!(windows) { assert!(spaced.starts_with("& "), "PowerShell calls a quoted program with &: {spaced}"); }
}
