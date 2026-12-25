//! Per-kind launch, session and reopen: the session a launch line names, the line that reopens it, and the restore round trip
//! through the launch file (start, record, restore) for each kind. No program is run: the launch lines are flag_args, the
//! same arguments a start is given. omp's arguments are pinned byte for byte (the regression), the others are checked against
//! what each program's own flags take.
use crate::common;
use common::*;
use tw_core::tern::launch::{self, Spec};
use tw_flow::agents::adapter;
use tw_flow::agents::session::{named_by, opencode_session_of, reopen_line, without_session};
use tw_flow::agents::start::{flag_args, StartOpts};
use tw_flow::exec::plan;

fn s(a: &[&str]) -> Vec<String> { a.iter().map(|x| x.to_string()).collect() }
fn launch_of(kind: &str, o: StartOpts) -> Vec<String> { flag_args(kind, &o).unwrap_or_else(|e| panic!("{kind}: {}", e.msg)) }
fn count(args: &[String], word: &str) -> usize { args.iter().filter(|a| a.as_str() == word).count() }
/// The launch as the board writes it (the file a tab's session reads back), then restored with Tern's restore flags.
fn restore(name: &str, program: &str, args: Vec<String>, session: &str, tern_flags: &[&str]) -> Result<Vec<String>, String> {
    launch::write_spec(&Spec { name: name.into(), program: program.into(), args, env: vec![], cwd: String::new(), session: session.into() }).unwrap();
    let spec = launch::read_spec(name).unwrap();
    let extra = s(tern_flags);
    plan(&spec, &extra).map(|p| p.args)
}
/// Words no reopen may carry: each would attach to or start a conversation other than the one named.
const NEVER: [&str; 5] = ["--continue", "-c", "--last", "--bg", "--background"];

#[test]
fn omp_launch_and_reopen_arguments_are_unchanged() {
    let _w = world();
    let launch = launch_of("omp", StartOpts { session: "s-1".into(), extra: s(&["-e", "hook.ts"]), ..Default::default() });
    assert_eq!(launch, ["--session-id", "s-1", "--auto-approve", "-e", "hook.ts"], "omp's start line");
    assert_eq!(named_by("omp", &launch), "s-1");
    assert_eq!(without_session("omp", &launch), ["--auto-approve", "-e", "hook.ts"]);
    let back = restore("tw-o-1", "omp", launch.clone(), "s-1", &["--resume", "C:/omp/sessions/2026_s-1.jsonl"]).unwrap();
    assert_eq!(back, ["--auto-approve", "-e", "hook.ts", "--resume", "C:/omp/sessions/2026_s-1.jsonl"], "omp's restore line");
    let resumed = launch_of("omp", StartOpts { resume: "s-1".into(), ..Default::default() });
    assert_eq!(resumed, ["--resume", "s-1", "--auto-approve"], "omp's resume line");
    assert_eq!(named_by("omp", &resumed), "s-1");
}

#[test]
fn the_session_a_line_names_is_read_per_kind_and_only_as_a_flag_or_a_first_word() {
    let _w = world();
    assert_eq!(named_by("claude", &s(&["--session-id", "c-1", "--model", "x"])), "c-1");
    assert_eq!(named_by("claude", &s(&["--resume", "c-2"])), "c-2");
    assert_eq!(named_by("pi", &s(&["--session-id", "p-1"])), "p-1");
    assert_eq!(named_by("opencode", &s(&["-m", "x", "--session", "ses_1"])), "ses_1");
    assert_eq!(named_by("codex", &s(&["resume", "t-1", "-m", "gpt"])), "t-1", "codex reopens by its subcommand");
    assert_eq!(named_by("codex", &s(&["-m", "resume", "--no-daemon"])), "", "a model called resume is not a subcommand");
    assert_eq!(named_by("codex", &s(&["--no-daemon"])), "", "a new codex conversation names none yet");
    assert_eq!(named_by("opencode", &s(&["--auto"])), "", "opencode names its conversation only once it has one");
    assert_eq!(named_by("claude", &s(&["--session-id"])), "", "a flag with no id names nothing");
    assert_eq!(named_by("no-such-kind", &s(&["--session-id", "x"])), "");
}

#[test]
fn a_reopen_carries_one_session_flag_and_never_a_continue_or_a_background_one() {
    let _w = world();
    let claude = launch_of("claude", StartOpts { session: "c-1".into(), access: "full".into(), ..Default::default() });
    let back = reopen_line("claude", &claude, "c-1").unwrap();
    assert_eq!(&back[..2], ["--resume", "c-1"]);
    assert_eq!(count(&back, "--session-id") + count(&back, "--resume"), 1, "{back:?}");
    let codex = launch_of("codex", StartOpts { resume: "t-1".into(), ..Default::default() });
    let back = reopen_line("codex", &codex, "t-1").unwrap();
    assert_eq!(&back[..2], ["resume", "t-1"], "codex's resume is its first word: {back:?}");
    assert_eq!(count(&back, "resume"), 1);
    let pi = launch_of("pi", StartOpts { session: "p-1".into(), ..Default::default() });
    let back = reopen_line("pi", &pi, "p-1").unwrap();
    assert_eq!(&back[..2], ["--session-id", "p-1"]);
    assert_eq!(count(&back, "--session-id"), 1, "pi's new and resume flag are one");
    let oc = launch_of("opencode", StartOpts { resume: "ses_1".into(), ..Default::default() });
    let back = reopen_line("opencode", &oc, "ses_1").unwrap();
    assert_eq!(count(&back, "--session"), 1);
    assert_eq!(&back[..2], ["--session", "ses_1"]);
    for (kind, line, id) in [("claude", claude, "c-1"), ("codex", codex, "t-1"), ("pi", pi, "p-1"), ("opencode", oc, "ses_1")] {
        let back = reopen_line(kind, &line, id).unwrap();
        for w in NEVER { assert!(!back.iter().any(|a| a == w), "{kind} reopen carries {w}: {back:?}"); }
    }
}

#[test]
fn a_session_not_known_yet_reopens_nothing_so_no_other_conversation_is_attached() {
    let _w = world();
    // codex and opencode name their conversation only once they have one: until then there is nothing to reopen.
    assert!(reopen_line("codex", &s(&["--no-daemon"]), "").is_none());
    assert!(reopen_line("opencode", &s(&["--auto"]), "").is_none());
    assert!(reopen_line("claude", &s(&["--dangerously-skip-permissions"]), "").is_none(), "no id, no reopen");
    assert!(reopen_line("pi", &s(&[]), "").is_none());
    assert!(reopen_line("omp", &s(&[]), "").is_none());
    // A name that is no kind has no reopen either.
    assert!(reopen_line("no-such-kind", &s(&["x"]), "x").is_none());
}

#[test]
fn codex_starts_unknown_and_is_restored_once_its_conversation_is_known() {
    let _w = world();
    // The first start names no conversation: a restore of it is refused, and nothing is started.
    let first = launch_of("codex", StartOpts::default());
    assert_eq!(named_by("codex", &first), "");
    let refused = restore("tw-c-1", "codex", first, "", &["--resume", "t-1.jsonl"]).unwrap_err();
    assert!(refused.contains("nothing was started"), "{refused}");
    // Once codex has named its thread, the board records it, and a restore of that thread resumes it, once.
    let learned = launch_of("codex", StartOpts { resume: "t-1".into(), ..Default::default() });
    let back = restore("tw-c-2", "codex", learned, "t-1", &["--resume", "t-1"]).unwrap();
    assert_eq!(&back[..2], ["resume", "t-1"], "{back:?}");
    assert_eq!(count(&back, "resume"), 1, "one session, never two: {back:?}");
    assert!(!back.iter().any(|a| a.contains("jsonl")), "Tern's file is not codex's argument: {back:?}");
}

#[test]
fn opencode_starts_unknown_and_reopens_its_session_by_session_flag() {
    let _w = world();
    let first = launch_of("opencode", StartOpts::default());
    assert!(!first.iter().any(|a| a == "--session"), "{first:?}");
    assert!(restore("tw-oc-1", "opencode", first, "", &["--resume", "x"]).is_err(), "no conversation known, none reopened");
    let learned = launch_of("opencode", StartOpts { resume: "ses_1".into(), model: "anthropic/x".into(), ..Default::default() });
    let back = restore("tw-oc-2", "opencode", learned, "ses_1", &["--resume", "ses_1"]).unwrap();
    assert_eq!(count(&back, "--session"), 1, "{back:?}");
    assert!(back.windows(2).any(|w| w == ["--session", "ses_1"]), "{back:?}");
    assert!(back.windows(2).any(|w| w == ["-m", "anthropic/x"]), "the model is kept: {back:?}");
}

#[test]
fn claude_reopens_its_own_session_id_and_never_a_running_background_one() {
    let _w = world();
    let id = adapter::new_session("claude").expect("claude names its own conversation");
    let first = launch_of("claude", StartOpts { session: id.clone(), ..Default::default() });
    assert_eq!(&first[..2], ["--session-id", id.as_str()]);
    let back = restore("tw-cl-1", "claude", first.clone(), &id, &["--resume", id.as_str()]).unwrap();
    assert_eq!(&back[..2], ["--resume", id.as_str()], "{back:?}");
    assert_eq!(count(&back, "--session-id"), 0, "claude refuses a second --session-id for a used id: {back:?}");
    assert_eq!(count(&back, &id), 1);
    for w in NEVER { assert!(!back.iter().any(|a| a == w), "{back:?}"); }
    // A restore of another claude conversation is refused, never attached to.
    let other = adapter::new_session("claude").unwrap();
    assert!(restore("tw-cl-2", "claude", first, &id, &["--resume", other.as_str()]).is_err());
}

#[test]
fn pi_restores_the_session_it_was_given_once() {
    let _w = world();
    let id = adapter::new_session("pi").unwrap();
    let first = launch_of("pi", StartOpts { session: id.clone(), ..Default::default() });
    let back = restore("tw-pi-1", "pi", first, &id, &["--resume", id.as_str()]).unwrap();
    assert_eq!(count(&back, "--session-id"), 1, "{back:?}");
    assert!(back.windows(2).any(|w| w == ["--session-id", id.as_str()]), "{back:?}");
}

#[test]
fn codex_learns_its_session_after_start_and_a_restore_resumes_it_once() {
    let _w = world();
    launch::write_spec(&Spec { name: "tw-learn-1".into(), program: "codex".into(), args: launch_of("codex", StartOpts::default()), env: vec![], cwd: String::new(), session: String::new() }).unwrap();
    launch::learn_session("tw-learn-1", "t-9").expect("the first id is learned");
    let spec = launch::read_spec("tw-learn-1").unwrap();
    assert_eq!(spec.session, "t-9");
    assert_eq!(&spec.args[..2], ["resume", "t-9"], "the stored line reopens it: {:?}", spec.args);
    assert!(launch::session_file("t-9").exists(), "the session is recorded under its id");
    let back = plan(&spec, &s(&["--resume", "t-9"])).unwrap().args;
    assert_eq!(count(&back, "resume"), 1, "{back:?}");
    assert!(launch::learn_session("tw-learn-1", "t-10").unwrap_err().contains("already names"), "a second id is refused");
}

#[test]
fn an_id_another_launch_holds_is_refused_and_nothing_is_written() {
    let _w = world();
    for n in ["tw-own-1", "tw-own-2"] {
        launch::write_spec(&Spec { name: n.into(), program: "codex".into(), args: launch_of("codex", StartOpts::default()), env: vec![], cwd: String::new(), session: String::new() }).unwrap();
    }
    launch::learn_session("tw-own-1", "t-shared").unwrap();
    let err = launch::learn_session("tw-own-2", "t-shared").unwrap_err();
    assert!(err.contains("already held"), "{err}");
    assert_eq!(launch::read_spec("tw-own-2").unwrap().session, "", "the refused launch names nothing");
    assert_eq!(launch::read_spec("tw-own-1").unwrap().session, "t-shared", "the holder keeps its session");
}

#[test]
fn a_launch_carrying_a_switch_a_reopen_must_not_have_is_not_reopened_by_id() {
    let _w = world();
    assert!(reopen_line("claude", &s(&["--session-id", "c-1", "--bg"]), "c-1").is_none());
    assert!(reopen_line("opencode", &s(&["--session", "ses_1", "--continue"]), "ses_1").is_none());
    assert!(reopen_line("codex", &s(&["resume", "t-1", "--last"]), "t-1").is_none());
    assert!(reopen_line("pi", &s(&["--session-id", "p-1", "--background"]), "p-1").is_none());
    assert!(reopen_line("claude", &s(&["--session-id", "c-1", "--model", "x"]), "c-1").is_some(), "other switches are kept");
}

#[test]
fn a_restore_names_exactly_the_session_the_launch_holds() {
    let _w = world();
    let claude = launch_of("claude", StartOpts { session: "c-1".into(), ..Default::default() });
    let spec = Spec { name: "tw-exact-1".into(), program: "claude".into(), args: claude, env: vec![], cwd: String::new(), session: "c-1".into() };
    assert!(plan(&spec, &s(&["--resume", "codex:c-1"])).is_err(), "an ACP handle is another conversation");
    assert!(plan(&spec, &s(&["--resume", "not-c-1-this-session"])).is_err(), "a substring is another conversation");
    assert!(plan(&spec, &s(&["--resume", "c-1"])).is_ok(), "the exact id restores");
}

#[test]
fn a_restore_accepts_the_bare_id_or_its_own_kind_prefix_and_refuses_any_other_handle() {
    let _w = world();
    let claude = launch_of("claude", StartOpts { session: "c-1".into(), ..Default::default() });
    let spec = Spec { name: "tw-token-1".into(), program: "claude".into(), args: claude, env: vec![], cwd: String::new(), session: "c-1".into() };
    assert!(plan(&spec, &s(&["--resume", "claude:c-1"])).is_ok(), "the kind's own ACP handle restores");
    assert!(plan(&spec, &s(&["--resume", "codex:c-1"])).is_err(), "another agent's handle is refused");
    assert!(plan(&spec, &s(&["--resume", "claude:c-1:extra"])).is_err(), "a longer handle is refused");
    assert!(plan(&spec, &s(&["--resume", "xclaude:c-1"])).is_err(), "a lookalike prefix is refused");
}

#[test]
fn codex_config_overrides_are_not_switches_and_a_fork_never_reopens() {
    let _w = world();
    let codex = s(&["resume", "t-1", "-c", "model_reasoning_effort=\"high\""]);
    assert!(reopen_line("codex", &codex, "t-1").is_some(), "-c is codex's config override, not continue");
    assert!(reopen_line("claude", &s(&["--session-id", "c-1", "-c"]), "c-1").is_none(), "-c stays a continue switch for claude");
    assert!(reopen_line("opencode", &s(&["--session", "ses_1", "--fork"]), "ses_1").is_none(), "a saved fork never reopens");
    assert!(reopen_line("codex", &s(&["resume", "t-1", "--fork"]), "t-1").is_none(), "a fork is refused for codex too");
}

#[test]
fn a_claude_fork_session_never_reopens() {
    let _w = world();
    assert!(reopen_line("claude", &s(&["--session-id", "c-1", "--fork-session"]), "c-1").is_none(), "claude's --fork-session forks a new session");
    assert!(reopen_line("claude", &s(&["--session-id", "c-1", "--model", "x"]), "c-1").is_some(), "other claude switches are kept");
}

/// OpenCode 1.18.34's own `session list --format json`, as it printed here (the probe run in an isolated XDG home).
const LISTED: &str = r#"[{"id":"ses_d5263ebdfffe9Hc3C6df9HFV2r","title":"probe","updated":1798209016947,"created":1798209016864,"projectId":"global","directory":"C:\\Users\\u086578\\wt"}]"#;
const NOTHELD: fn(&str) -> bool = |_| false;

#[test]
fn an_opencode_listing_gives_the_one_session_its_launch_made_or_none() {
    let _w = world();
    let cwd = if cfg!(windows) { r"C:\Users\u086578\wt" } else { "/home/u/wt" };
    let listed = if cfg!(windows) { LISTED.to_string() } else { LISTED.replace(r"C:\\Users\\u086578\\wt", "/home/u/wt") };
    assert_eq!(opencode_session_of(&listed, cwd, 1798209016000, &NOTHELD).unwrap(), "ses_d5263ebdfffe9Hc3C6df9HFV2r", "created after the start");
    assert!(opencode_session_of(&listed, cwd, 1798209017000, &NOTHELD).is_err(), "created before the launch is another conversation");
    assert!(opencode_session_of(&listed, "/elsewhere", 1798209016000, &NOTHELD).is_err(), "another folder is another conversation");
    assert!(opencode_session_of(&listed, cwd, 1798209016000, &|id| id.starts_with("ses_d5")).is_err(), "a session another launch holds is not this one");
    let two = LISTED.replace("]", &format!(",{}]", LISTED.trim_start_matches('[').trim_end_matches(']').replace("ses_d5263ebdfffe9Hc3C6df9HFV2r", "ses_other")));
    let two = if cfg!(windows) { two } else { two.replace(r"C:\\Users\\u086578\\wt", "/home/u/wt") };
    assert!(opencode_session_of(&two, cwd, 1798209016000, &NOTHELD).is_err(), "two sessions since the launch: none is known to be the launch's");
    assert!(opencode_session_of("not json", cwd, 0, &NOTHELD).is_err(), "a listing that is not JSON learns nothing");
}

#[test]
fn an_opencode_launch_learns_its_session_once_and_a_restore_names_it_without_a_second_one() {
    let w = world();
    let cwd = w.root.display().to_string();
    let name = "tw-oc-learn";
    let args = flag_args("opencode", &StartOpts { model: "anthropic/claude-opus-5-5".into(), folder: w.root.clone(), ..Default::default() }).unwrap();
    launch::write_spec(&Spec { name: name.into(), program: "opencode".into(), args: args.clone(), env: vec![], cwd: cwd.clone(), session: String::new() }).unwrap();
    launch::mark_started(name, 1798209016000).unwrap();
    assert_eq!(launch::read_spec(name).unwrap().session, "", "a fresh OpenCode names no session yet");
    let listing = LISTED.replace(r"C:\\Users\\u086578\\wt", &cwd.replace('\\', r"\\"));
    assert_eq!(launch::learn_opencode(name, &listing).unwrap(), "ses_d5263ebdfffe9Hc3C6df9HFV2r");
    let learned = launch::read_spec(name).unwrap();
    assert_eq!(learned.session, "ses_d5263ebdfffe9Hc3C6df9HFV2r");
    assert_eq!(learned.args, ["--session", "ses_d5263ebdfffe9Hc3C6df9HFV2r", "--auto", "-m", "anthropic/claude-opus-5-5"], "the reopen names the session once");
    assert!(launch::learn_opencode(name, &listing).is_err(), "a launch that already names one learns no other");
    let other = "tw-oc-other";
    launch::write_spec(&Spec { name: other.into(), program: "opencode".into(), args: args.clone(), env: vec![], cwd: cwd.clone(), session: String::new() }).unwrap();
    launch::mark_started(other, 1798209016000).unwrap();
    assert!(launch::learn_opencode(other, &listing).is_err(), "a session another launch holds is never given to a second one");
    assert_eq!(launch::read_spec(other).unwrap().session, "", "nothing is written on a refusal");
}

#[test]
fn a_pane_record_names_its_launch_until_the_pane_is_gone() {
    let _w = world();
    launch::bind_pane("57", "tw-oc-pane").unwrap();
    assert_eq!(launch::name_of_pane("57").as_deref(), Some("tw-oc-pane"));
    assert!(launch::bind_pane("../57", "tw-oc-pane").is_err(), "a pane number that is not digits is refused");
    launch::unbind_pane("57");
    assert_eq!(launch::name_of_pane("57"), None, "a closed pane is forgotten, so a later pane with its number is not handed the launch");
}

#[test]
fn an_opencode_folder_with_other_separators_or_a_trailing_one_is_the_launch_folder() {
    let _w = world();
    let listed = r#"[{"id":"ses_sep_1","created":9999999999999,"directory":"C:/Users/u086578/wt/"}]"#;
    assert_eq!(opencode_session_of(listed, r"C:\Users\u086578\wt", 0, &NOTHELD).unwrap(), "ses_sep_1", "backslashes and a trailing separator name the same folder");
    assert!(opencode_session_of(listed, r"C:\Users\u086578\other", 0, &NOTHELD).is_err(), "a different folder is not the launch's");
}
