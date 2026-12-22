//! A task's temporary files (crates/core/src/temp.rs, crates/flow/src/leftovers.rs): its agent and reviewer start with
//! its own temporary folder as TMPDIR and are told to keep everything temporary there; when it ends (done, archived,
//! removed) that folder goes, a kept worktree stays, and its line says what was freed; on a nearly full disk a start
//! waits in the queue with a plain line, and starts once there is room. A small disk (a `/tmp` of 3.4 GB) keeps free
//! `board.diskFree`, never more than half of itself; a task that waits for room says "waiting for disk space" everywhere,
//! never "waiting for a free slot".
use crate::common;
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use tw_flow::actions::{archive, finish_line};
use tw_flow::json::*;

fn has(text: &str, re: &str) -> bool { regex::Regex::new(re).unwrap().is_match(text) }
/// A file of `mb` megabytes at `p`, its folders made.
fn fill(p: &Path, mb: usize) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, vec![7u8; mb * 1_000_000]).unwrap(); }
/// Every disk has `free` bytes free of `size` in all.
const GB: u64 = 1_000_000_000;
fn disk_is(free: u64, size: u64) { unsafe { std::env::set_var("TERN_WINGMAN_FREE", free.to_string()); std::env::set_var("TERN_WINGMAN_SIZE", size.to_string()) } }

#[test]
// The pane's env line is POSIX (export NAME=...); Windows panes run PowerShell, whose env line is not tested here.
#[cfg(unix)]
fn the_agent_and_the_reviewer_start_with_the_task_s_own_temporary_folder_and_are_told_to_keep_temporary_things_there() {
    let w = world();
    let id = to_approval(&w, "Work");
    let t = task(&id);
    let tmp = tw_flow::temp::of(&t);
    assert_eq!(t.s("tmp"), tmp.display().to_string());
    assert!(tmp.starts_with(tw_flow::temp::board_base()) && tmp.ends_with(short(&id)), "{}", tmp.display());
    assert!(tmp.display().to_string().len() < tw_flow::temp::root().display().to_string().len() + 60, "short, for the sockets programs make in it");
    tw_flow::temp::made(&t);
    assert_eq!(tw_flow::sys::mode_bits(&std::fs::metadata(&tmp).unwrap()) & 0o777, 0o700);
    // the board hands a worktree's space no environment: the pane's shell is given it right before the program starts,
    // with the task's id and its own folder among the reports
    let env = tw_flow::temp::env(&t);
    let names: Vec<&str> = env.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(names, ["TMPDIR", "TMP", "TEMP", "CLAUDE_CODE_TMPDIR", "TERN_WINGMAN_ID", "TERN_WINGMAN_TASK_REPORTS"]);
    assert!(env[..4].iter().all(|(_, v)| *v == tmp.display().to_string()));
    assert_eq!(env[4].1, id);
    let rules = tw_flow::delegate::rules::rules(&t);
    assert!(rules.contains(&format!("in your own temporary folder, {} (your $TMPDIR), never loose in /tmp or in a home folder", tmp.display())), "{rules}");
    let ch = tw_flow::store::settings::lookup::work(Some(&t));
    let brief = tw_flow::finish::review_brief::review_brief(&t, &tw_flow::finish::review_brief::Brief { text: "Done.", change: None, to_land: false, ch: &ch, earlier: None, check: "" });
    assert!(brief.contains(&format!("in your own temporary folder, {}", tmp.display())), "{brief}");
    assert!(tw_flow::temp::in_task_folder(&tmp.join("claude-1000")) && !tw_flow::temp::in_task_folder(Path::new("/srv/proj")));
}

#[test]
fn a_done_task_s_temporary_folder_goes_with_its_clean_up_and_its_line_says_what_was_freed() {
    let w = world();
    let id = to_approval(&w, "Work");
    let t = task(&id);
    let tmp = tw_flow::temp::of(&t);
    fill(&tmp.join("preview/node_modules/big.bin"), 2);
    finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert!(!tmp.exists());
    assert!(has(t.s("msg"), r"Freed \d+ MB of temporary files\.$"), "{}", t.s("msg"));
}

#[test]
fn a_kept_worktree_stays_but_its_temporary_files_go_and_archive_and_remove_take_them_too() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    // kept: unsaved work in it. The worktree stays, what was temporary goes.
    let id = to_approval(&w, "Kept");
    let t = task(&id);
    std::fs::write(Path::new(t.s("worktree")).join("unsaved.txt"), "x\n").unwrap();
    fill(&tw_flow::temp::of(&t).join("smoke/install.bin"), 2);
    tw_flow::actions::filing::report(&id, tw_flow::actions::filing::Report { state: "done".into(), ..Default::default() }).unwrap();
    let t = settle(&id);
    assert!(t.arr("kept").iter().any(|k| text(k).contains("uncommitted changes")), "{:?}", t.at("kept"));
    assert!(Path::new(t.s("worktree")).join("unsaved.txt").exists());
    assert!(!tw_flow::temp::of(&t).exists());
    assert!(t.s("msg").contains("Kept: ") && t.s("msg").contains("Freed "), "{}", t.s("msg"));
    // archived: its space closes with its agent, and its temporary files go
    w.script(json!({ "worker": [{ "status": "idle" }] }));
    let a = w.add("Archived");
    delegate(&a);
    let ta = settle(&a);
    fill(&tw_flow::temp::of(&ta).join("x.bin"), 1);
    let ta = archive::archive(&a).unwrap();
    assert!(!tw_flow::temp::of(&ta).exists());
    assert!(has(ta.s("msg"), r"Freed \d+ MB of temporary files\.$"), "{}", ta.s("msg"));
    // removed: the same, before its record goes
    w.script(json!({ "worker": [{ "status": "idle" }] }));
    let r = w.add("Removed");
    delegate(&r);
    let tr = settle(&r);
    let tmp = tw_flow::temp::of(&tr);
    fill(&tmp.join("x.bin"), 1);
    archive::clear(&r).unwrap();
    assert!(!tmp.exists());
}

#[test]
fn a_working_task_keeps_its_temporary_files_and_nothing_the_environment_points_into_is_ever_removed() {
    let w = world();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Working");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working");
    let tmp = tw_flow::temp::of(&t);
    fill(&tmp.join("x.bin"), 1);
    tw_flow::clock::advance(30 * 86_400_000);
    tw_flow::leftovers::sweep::sweep();
    assert!(tmp.exists());
    // a PATH entry of yours in an old scratchpad (a bun installed there) keeps that folder, whatever else is true
    let gone = w.base.join("old-scratch");
    fill(&gone.join("s/bun/bin/bun"), 1);
    assert!(!tw_flow::leftovers::guarded(&gone));
    let path = std::env::var("PATH").unwrap_or_default();
    unsafe { std::env::set_var("PATH", std::env::join_paths(std::iter::once(gone.join("s/bun/bin")).chain(std::env::split_paths(&path))).unwrap()) };
    assert!(tw_flow::leftovers::guarded(&gone));
    assert_eq!(tw_flow::leftovers::remove(&gone), 0);
    unsafe { std::env::set_var("PATH", path) };
    assert!(gone.exists());
    // the home folder, the board's own folders and your repos are never removed
    for p in [tw_flow::store::files::user_home(), tw_flow::store::files::data_dir(), w.root.clone(), w.base.clone()] { assert!(tw_flow::leftovers::guarded(&p), "{}", p.display()); }
}

#[test]
fn on_a_nearly_full_disk_a_start_sweeps_then_waits_in_the_queue_with_a_plain_line_and_starts_once_there_is_room() {
    let w = world();
    unsafe { std::env::set_var("TERN_WINGMAN_FREE", "3100000000") };
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Big build");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "queued");
    let host = tw_flow::util::hostname();
    assert!(t.s("msg").starts_with(&format!("Disk nearly full on {host}: 3.1 GB free on ")), "{}", t.s("msg"));
    assert!(t.s("msg").contains("this task starts once 5.0 GB is free (board.diskFree). Free some space: tern-wingman sweep"), "{}", t.s("msg"));
    assert!(!t.b("worktree") && !calls(&w).iter().any(|c| c.starts_with("agent.start")), "nothing was started");
    assert!(tw_flow::store::files::data_dir().join("sweep.json").exists(), "the sweep ran first");
    // still no room: the queue starts no runner for it
    assert!(tw_flow::actions::start::start_queued(&w.socket).is_empty());
    // room again: it starts by itself
    unsafe { std::env::set_var("TERN_WINGMAN_FREE", "1000000000000") };
    assert_eq!(tw_flow::actions::start::start_queued(&w.socket), vec![id.clone()]);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working");
    assert!(!t.b("diskWait"));
    // 0: never waits
    tw_flow::store::settings::change::set_value("board.diskFree", &json!(0), &tw_flow::store::settings::lookup::Scope::you()).unwrap();
    unsafe { std::env::set_var("TERN_WINGMAN_FREE", "1") };
    assert!(tw_flow::leftovers::room::low(&t).is_none());
}

#[test]
fn a_board_command_a_task_s_agent_runs_leaves_that_task_s_temporary_folder_behind() {
    let w = world();
    let id = w.add("Agent's own");
    let _ = tw_flow::temp::made(&task(&id));
    let names = ["TMPDIR", "TMP", "TEMP", "CLAUDE_CODE_TMPDIR", "TERN_WINGMAN_ID", "TERN_WINGMAN_TASK_REPORTS"];
    let had: Vec<_> = names.iter().map(|k| std::env::var_os(k)).collect();
    let env = tw_flow::temp::env(&task(&id));
    assert_eq!(env.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), names);
    for (k, v) in env { unsafe { std::env::set_var(k, v) } }
    tw_flow::temp::leave_task_env();
    for k in names { assert!(std::env::var_os(k).is_none(), "{k}"); }
    // a TMPDIR of yours stays (a path of its own)
    let mine = PathBuf::from("/var/tmp/mine");
    unsafe { std::env::set_var("TMPDIR", &mine) };
    tw_flow::temp::leave_task_env();
    assert_eq!(std::env::var_os("TMPDIR"), Some(mine.into()));
    for (k, v) in names.iter().zip(had) { match v { Some(v) => unsafe { std::env::set_var(k, v) }, None => unsafe { std::env::remove_var(k) } } }
}

#[test]
fn a_disk_smaller_than_twice_board_disk_free_needs_half_of_itself_free_and_its_line_says_so() {
    let w = world();
    // 3.4 GB in all, 2 GB free: more than its half (1.7 GB), so the task starts.
    disk_is(2 * GB, 3_400_000_000);
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let a = w.add("Fits");
    delegate(&a);
    assert_eq!(settle(&a).s("stage"), "working");
    assert_eq!(tw_flow::leftovers::room::need_on(Some(3_400_000_000)), 1_700_000_000);
    // 1.2 GB free: it waits, and its line says the amount that disk needs, and why it is less than board.diskFree.
    disk_is(1_200_000_000, 3_400_000_000);
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let b = w.add("Waits");
    delegate(&b);
    let t = settle(&b);
    assert_eq!(t.s("stage"), "queued");
    let host = tw_flow::util::hostname();
    assert!(t.s("msg").starts_with(&format!("Disk nearly full on {host}: 1.2 GB free on ")), "{}", t.s("msg"));
    assert!(regex::Regex::new(r"; this task starts once 1\.7 GB is free \(\S+ is only 3\.4 GB in all, so it needs 1\.7 GB free, not the 5\.0 GB of board\.diskFree\)\. Free some space: tern-wingman sweep").unwrap().is_match(t.s("msg")), "{}", t.s("msg"));
    assert!(Path::new(&t.at("diskWait").s("on")).is_absolute(), "the disk it waits for: {}", t.at("diskWait"));
    // A big disk still needs all of board.diskFree, and says nothing more.
    disk_is(3_100_000_000, 100 * GB);
    let l = tw_flow::leftovers::room::low(&t).unwrap();
    assert_eq!(l.need, 5 * GB);
    assert!(l.line().contains("this task starts once 5.0 GB is free (board.diskFree). Free"), "{}", l.line());
    // 0: never waits, on a small disk too.
    tw_flow::store::settings::change::set_value("board.diskFree", &json!(0), &tw_flow::store::settings::lookup::Scope::you()).unwrap();
    disk_is(1, 3_400_000_000);
    assert!(tw_flow::leftovers::room::low(&t).is_none());
}

#[test]
fn a_task_that_waits_for_disk_space_says_so_everywhere_and_one_that_waits_for_a_slot_still_says_a_free_slot() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.agents": 1, "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "status": "working" }, { "status": "working" }] }));
    let a = w.add("First at work");
    delegate(&a);
    assert_eq!(settle(&a).s("stage"), "working");
    // No free slot: both wait for one, in the same words as ever.
    let d = w.add("Waits for disk");
    tw_flow::clock::advance(1000);
    delegate(&d);
    let s = w.add("Waits for a slot");
    tw_flow::clock::advance(1000);
    delegate(&s);
    let queued_row = |id: &str| { let mut rows = board_rows(); tw_flow::shown::queue::number(&mut rows); tw_flow::shown::states::as_row(rows.iter().find(|r| r.s("id") == id).unwrap()) };
    assert_eq!(tw_flow::shown::states::standing(&queued_row(&d)), "waiting for a free slot, Q#1");
    // A slot frees on a small disk without room: the first waits for disk space now, its place in the queue kept.
    disk_is(1_200_000_000, 3_400_000_000);
    let agents = |n: i64| tw_flow::store::settings::change::set_value("board.agents", &json!(n), &tw_flow::store::settings::lookup::Scope::you()).unwrap();
    agents(2);
    assert_eq!(tw_flow::actions::start::start_queued(&w.socket), vec![d.clone()]);
    agents(1);
    let t = settle(&d);
    assert!(t.s("stage") == "queued" && t.b("diskWait"), "{t:?}");
    assert_eq!(task(&s).s("stage"), "queued");
    let r = queued_row(&d);
    assert_eq!(tw_flow::shown::states::standing(&r), "waiting for disk space, Q#1");
    assert_eq!(tw_flow::shown::states::standing(&queued_row(&s)), "waiting for a free slot, Q#2");
    // `list` and `details`.
    let (_, said) = tern_wingman::cli::tasks::command("list", &tern_wingman::cli::flags::parse(&["list".to_string()])).unwrap();
    assert!(said.lines().any(|l| l.contains("Waits for disk") && l.contains("· waiting for disk space, Q#1")), "{said}");
    assert!(said.lines().any(|l| l.contains("Waits for a slot") && l.contains("· waiting for a free slot, Q#2")), "{said}");
    let det = finish_line::details(&d).unwrap();
    assert_eq!(det.at("queue").s("words"), "waiting for disk space, Q#1");
}
