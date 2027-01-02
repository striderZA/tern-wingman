//! What the tests share: a world of their own (a temporary board folder, a git repo, a fake Tern plugin answering in the
//! test's thread, a fake gh and opener), and running what would have been detached runners until nothing moves. No model
//! calls, no real Tern, no real board.
pub mod gh;
pub mod origin;
pub mod peer;
pub mod probe;
pub mod plugin;
pub mod procs;
pub mod recovery;
pub mod script;
pub mod template;
pub mod worktrees;
pub use origin::{reach, reach_push, ORIGIN_URL};
pub use recovery::*;

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard};
use tw_flow::json::*;

/// A world sets this process's environment, which every test file shares (they are one test program): one test at a
/// time in all of them.
static ONE: Mutex<()> = Mutex::new(());
fn one_at_a_time() -> MutexGuard<'static, ()> { ONE.lock().unwrap_or_else(|e| e.into_inner()) }
static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// The flow still takes a socket argument: it names the Tern session the board is for (tern::cli::current_session).
const SOCKET: &str = "default";
pub struct World { pub base: PathBuf, pub root: PathBuf, pub peer: Rc<peer::FakePeer>, pub gh: Rc<gh::FakeGh>, pub socket: String, _one: MutexGuard<'static, ()> }
#[derive(Default)]
pub struct Opts { pub repo: bool, pub settings: Value, pub repo_settings: Option<Value>, pub origin: bool }
pub fn git(cwd: &Path, a: &[&str]) -> String { worktrees::git(cwd, a).unwrap_or_else(|e| panic!("git {a:?}: {e}")) }
/// A path as a POSIX shell sees it: forward slashes on Windows, unchanged on Unix.
pub fn sh_path(p: &Path) -> String { p.display().to_string().replace('\\', "/") }
#[cfg(unix)]
pub fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}
#[cfg(not(unix))]
pub fn executable(_path: &Path) {}
/// A fresh temp folder for a script test, removed if it already existed from an earlier run.
pub fn fresh_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
fn set(k: &str, v: &str) { unsafe { std::env::set_var(k, v) } }
/// Makes every file and folder under `p` writable, so it can be removed (a read-only file cannot be, on Windows).
/// Links are not followed: a link's target is not the world's to change.
fn clear_read_only(p: &Path) {
    #[cfg(unix)]
    { let _ = std::process::Command::new("chmod").args(["-R", "u+w"]).arg(p).status(); }
    #[cfg(windows)]
    {
        let Ok(m) = std::fs::symlink_metadata(p) else { return };
        if m.file_type().is_symlink() { return; }
        if m.is_dir() { if let Ok(entries) = std::fs::read_dir(p) { for e in entries.flatten() { clear_read_only(&e.path()); } } }
        let mut perm = m.permissions();
        if perm.readonly() { perm.set_readonly(false); let _ = std::fs::set_permissions(p, perm); }
    }
}
pub fn world() -> World { world_with(Opts { repo: true, ..Default::default() }) }
/// A world without a repo: enough for tests of settings and pure code, without copying a template repo.
pub fn bare_world() -> World { world_with(Opts::default()) }
/// A world with an origin and no automatic review, for pull-request tests; `more` adds settings.
pub fn pr_world(more: Value) -> World {
    let mut s = json!({ "review.when": "never" });
    for (k, v) in more.as_object().cloned().unwrap_or_default() { s[k] = v; }
    world_with(Opts { repo: true, origin: true, settings: s, ..Default::default() })
}
pub fn world_with(o: Opts) -> World {
    let one = one_at_a_time();
    tw_flow::clock::set(None);
    let base = std::env::temp_dir().join(format!("tw-test-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("home")).unwrap();
    // Without the verbatim prefix Windows adds (\\?\), which git refuses as a path.
    let base = tw_flow::sys::plain_path(tw_flow::sys::canonicalize(&base).unwrap());
    let b = |p: &str| base.join(p).display().to_string();
    for k in ["HERDR_ENV", "HERDR_SESSION", "TMUX", "NO_COLOR", "XDG_DATA_HOME", "TERN_CONFIG_DIR", "TERN_WINGMAN_DATA_DIR", "TERN_WINGMAN_CONFIG_DIR", "TERN_WINGMAN_REPORTS_DIR", "TERN_WINGMAN_PROGRESS", "TERN_WINGMAN_SANDBOX", "TERN_WINGMAN_BOXED", "TERN_WINGMAN_RETRY_MS", "TERN_WINGMAN_ENDED_MS", "TERN_WINGMAN_QUIET_MS", "TERN_WINGMAN_READY_MS", "TERN_WINGMAN_SUBMIT_MS", "TERN_WINGMAN_SUBMIT_MAX_MS", "TERN_WINGMAN_TICK_MS", "TERN_WINGMAN_SIZE", "TERN_WINGMAN_LAUNCH_MS", "TERN_WINGMAN_LAUNCH_STEP_MS", "TERN_WINGMAN_CRASH_SETTLE_MS", "TERN_WINGMAN_PANE_GRACE_MS", "TERN_WINGMAN_PROCESS_MS"] { unsafe { std::env::remove_var(k) } }
    std::fs::create_dir_all(base.join("tmp")).unwrap();
    // Agent-home variables the user may have set: unset, so omp finds its own folder under the test home.
    // The provider checks (models/listed.rs own_provider) read these: a developer's own values must not decide a test.
    for k in ["CLAUDE_CONFIG_DIR", "OMP_PROFILE", "CODEX_HOME", "TERN_WINGMAN_CODEX_TOML", "ANTHROPIC_BASE_URL", "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX", "CLAUDE_CODE_USE_FOUNDRY"] { unsafe { std::env::remove_var(k) } }
    // The Tern home is the test's own: never the user's ~/.tern-wingman.
    for (k, v) in [("HOME", b("home")), ("TERN_WINGMAN_TMP", b("tmp")), ("TERN_WINGMAN_HOME", b("sw")), ("XDG_CONFIG_HOME", b("home/.config")), ("XDG_STATE_HOME", b("home/.state")), ("XDG_DATA_HOME", b("home/.local/share")),
        ("TERN_CONFIG_DIR", b("tern")),
        ("PI_CODING_AGENT_DIR", b("pi")),
    ] { set(k, &v); }
    for (k, v) in [("TERN_WINGMAN_TESTING", "1"), ("TERN_WINGMAN_INLINE", "1"), ("TERN_WINGMAN_SETTLE_MS", "0"), ("TERN_WINGMAN_PR_LAG_MS", "0"), ("TERN_WINGMAN_FETCH_PAUSE_MS", "0"), ("TERN_WINGMAN_READY_STEP_MS", "0"), ("TERN_WINGMAN_POLL_MS", "20"),
        ("TERN_WINGMAN_NO_KEEPER", "1"), ("TERN_WINGMAN_NO_SWEEP", "1"), ("TERN_WINGMAN_FREE", "1000000000000"), ("TERN_WINGMAN_NO_HOOK", "1"), ("TERN_WINGMAN_NO_MODEL_LIST", "1"), ("TERN_WINGMAN_READ_MS", "0"), ("TERN_WINGMAN_PANE_GRACE_MS", "0"),
        ("GIT_AUTHOR_NAME", "tester"), ("GIT_AUTHOR_EMAIL", "t@test"), ("GIT_COMMITTER_NAME", "tester"), ("GIT_COMMITTER_EMAIL", "t@test"), ("GIT_CONFIG_GLOBAL", "/dev/null"), ("GIT_CONFIG_NOSYSTEM", "1")] { set(k, v); }
    // Windows finds the user's folders through these, not HOME: the test's own, as HOME is.
    #[cfg(windows)]
    for (k, v) in [("USERPROFILE", b("home")), ("LOCALAPPDATA", b("home/AppData/Local")), ("APPDATA", b("home/AppData/Roaming"))] { set(k, &v); }
    let data = tw_flow::store::files::data_dir();
    let config = tw_flow::store::files::config_dir();
    std::fs::create_dir_all(&data).unwrap(); std::fs::create_dir_all(&config).unwrap();
    // Every agent program counts as installed, without being run for its version.
    let now = tw_flow::clock::now();
    let versions: tw_flow::json::Map<String, Value> = tw_flow::agents::kinds::all().map(|k| (k.name.to_string(), json!({ "v": "9.9.9", "at": now, "found": true }))).collect();
    std::fs::write(data.join("versions.json"), Value::Object(versions).to_string()).unwrap();
    let mut settings = json!({ "coordinator.agent": "none" });
    for (k, v) in o.settings.as_object().cloned().unwrap_or_default() { settings[k] = v; }
    std::fs::write(config.join("config.json"), settings.to_string()).unwrap();
    let root = base.join("proj");
    if o.repo {
        // A copy of the template repo of this kind (template.rs): the commit, branch, upstream and remote a fresh repo
        // gets, with no git call. The origin is the copy's own bare repo, and the GitHub URL (ORIGIN_URL) reaches it by
        // insteadOf: gh is asked for o/r, as for the real one.
        template::copy_into(&template::of(o.origin, o.repo_settings.as_ref()), &base, o.origin);
        if o.origin { origin::reach_new(&root, &base.join("origin.git").display().to_string()); }
    } else {
        std::fs::create_dir_all(&root).unwrap();
    }
    // The fake Tern plugin answers for this thread's operations (tern::cli), from an empty board.
    let peer = Rc::new(peer::FakePeer::default());
    tw_flow::tern::cli::set_fake(Some(peer.clone()));
    // gh too: never the real program, never the network.
    let gh = Rc::new(gh::FakeGh::default());
    { let g = gh.clone(); tw_flow::flow::git::set_fake_gh(Some(Rc::new(move |a: &[String]| g.run(a)))); }
    // And the browser's opener: no test launches a real browser.
    tw_flow::opener::set_fake(Some(Rc::new(|_| Ok(()))));
    World { base, root, peer, gh, socket: SOCKET.into(), _one: one }
}
impl Drop for World {
    // Out of the world's folder before it goes (a test may have gone into it): the other tests run in this same
    // process, and a program they start would find its folder gone.
    fn drop(&mut self) { let _ = std::env::set_current_dir(env!("CARGO_MANIFEST_DIR")); tw_flow::tern::cli::set_fake(None); tw_flow::flow::git::set_fake_gh(None); tw_flow::opener::set_fake(None); tw_flow::clock::set(None); tw_flow::runner::JOBS.with(|j| j.borrow_mut().clear()); clear_read_only(&self.base); let _ = std::fs::remove_dir_all(&self.base); }
}
impl World {
    /// The scripted turns, by role (peer.rs: the agent script player).
    pub fn script(&self, s: Value) { *self.peer.script.borrow_mut() = s; }
    pub fn state(&self) -> Value { self.peer.st.borrow().clone() }
    pub fn patch(&self, f: impl FnOnce(&mut Value)) { f(&mut self.peer.st.borrow_mut()); }
    pub fn pane_of(&self, t: &Obj) -> Value { self.state().arr("panes").iter().find(|p| p.s("pane_id") == t.at("link").s("pane")).cloned().unwrap_or(Value::Null) }
    pub fn root_str(&self) -> String { self.root.display().to_string() }
    /// What the fake gh answers from now on (gh.rs).
    pub fn gh_says(&self, c: Value) { *self.gh.cfg.borrow_mut() = c; }
    pub fn add(&self, title: &str) -> String { tw_flow::actions::filing::add(&self.root, title, Default::default()).unwrap().t("id") }
}
/// A task as the board names it in words: its repo's key and its number (`PRJ-1` for proj/1).
pub fn short(id: &str) -> String { tw_flow::store::keys::say_id(id, &tw_flow::store::keys::repo_keys()) }
pub fn task(id: &str) -> Obj { tw_flow::store::tasks::get(id).unwrap_or_else(|| panic!("no task {id}")) }
/// One forced housekeeping pass, as the keeper or any hook runs it.
pub fn housekeep(w: &World) { tw_flow::housekeeping::housekeeping(&w.socket, tw_flow::housekeeping::Force::Yes); }
/// Run the jobs that would have been detached runners, once.
pub fn drain_jobs() { tw_flow::runner::drain_jobs(&|job, id, extra| { tw_flow::jobs::run_job(job, id, extra); }); }
/// Whether `sha` is in `dir`'s HEAD history.
pub fn holds(dir: &Path, sha: &str) -> bool { worktrees::git(dir, &["merge-base", "--is-ancestor", sha, "HEAD"]).is_ok() }
/// A task's worktree folder.
pub fn tree(t: &Obj) -> &Path { Path::new(t.s("worktree")) }
/// Commit `files` to main in the world's repo and return the new commit.
pub fn main_moves(w: &World, files: &[(&str, &str)]) -> String {
    for (f, body) in files { std::fs::write(w.root.join(f), body).unwrap(); }
    git(&w.root, &["add", "-A"]);
    git(&w.root, &["commit", "-qm", "main moves"]);
    git(&w.root, &["rev-parse", "HEAD"])
}
/// Run the jobs that would have been detached runners, until nothing moves.
pub fn settle(id: &str) -> Obj {
    let seen = || { let t = tw_flow::store::tasks::get(id).unwrap_or_default(); let mut h = t.at("handled").clone(); if let Some(o) = h.as_object_mut() { o.remove("at"); } let mut l = t.at("last").clone(); if let Some(o) = l.as_object_mut() { o.remove("at"); } json!([t.at("stage"), h, t.at("armedAt"), l]).to_string() };
    for _ in 0..12 {
        drain_jobs();
        let before = seen();
        // The hook looks at the task's pane between the jobs, as the board's own tick does (v1.0.0 common/mod.rs settle).
        let pane = task(id).at("link").s("pane").to_string();
        if !pane.is_empty() { tw_flow::hook::on_pane(SOCKET, &pane); }
        if tw_flow::runner::JOBS.with(|j| j.borrow().is_empty()) && seen() == before { break; }
    }
    task(id)
}
/// A task's row as the board reads it: what is saved, with the Tern layer's reading of its agent (state, note, review).
pub fn row(id: &str) -> Obj {
    let t = task(id);
    let live = tw_flow::flow::task::live_of(&t);
    let s = tw_flow::state::show(&t, &live, tw_flow::clock::now());
    let mut r = t.clone();
    r.put("live", live);
    r.put("state", s.state);
    r.put("kind", s.kind.map(|k| json!(k)).unwrap_or(Value::Null));
    r.put("note", s.msg);
    r.put("asReview", s.review);
    r
}
/// The rows of every task on the board, as `row` reads them.
pub fn board_rows() -> Vec<Obj> { tw_flow::store::tasks::shared(tw_flow::store::tasks::ListOpts { include_archived: true, ..Default::default() }).iter().map(|t| row(&t.s("id"))).collect() }
pub fn delegate(id: &str) { tw_flow::actions::start::delegate(id, vec![]).unwrap_or_else(|e| panic!("delegate {id}: {}", e.msg)); }
pub fn read(p: &Path) -> String { std::fs::read_to_string(p).unwrap_or_default() }
/// The pane's agent, as the fake Tern plugin has it now.
pub fn agent_of(w: &World, pane: &str) -> Value { w.state().arr("panes").iter().find(|p| p.s("pane_id") == pane).map(|p| p.at("agent").clone()).unwrap_or(Value::Null) }
pub fn prompts(w: &World, pane: &str) -> Vec<String> { agent_of(w, pane).arr("prompts").iter().map(text).collect() }
pub fn pane_prompts(w: &World, id: &str) -> Vec<String> { prompts(w, task(id).at("link").s("pane")) }
pub fn agent_on_task(w: &World, id: &str) -> Value { agent_of(w, task(id).at("link").s("pane")) }
pub fn said_times(w: &World, id: &str, words: &str) -> usize { agent_on_task(w, id).arr("prompts").iter().filter(|x| text(x).contains(words)).count() }
pub fn matching_calls(w: &World, re: &str) -> Vec<String> { let r = regex::Regex::new(re).unwrap(); calls(w).into_iter().filter(|c| r.is_match(c)).collect() }
pub fn call_count(w: &World, re: &str) -> usize { matching_calls(w, re).len() }
pub fn submit_waits(ready: i64, submit: i64) { unsafe { std::env::set_var("TERN_WINGMAN_READY_MS", ready.to_string()); std::env::set_var("TERN_WINGMAN_SUBMIT_MS", submit.to_string()); } }
pub fn submit_tell(id: &str, words: &str) { tw_flow::actions::talk::tell(id, words, false).unwrap(); }
pub fn first_agent(w: &World, f: impl FnOnce(&mut Value)) { w.patch(|s| { if let Some(p) = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.at("agent").is_object()) { f(&mut p["agent"]); } }); }
pub fn kept(t: &Obj) -> String { t.arr("kept").first().map(text).unwrap_or_default() }
pub fn workspace_open(w: &World, t: &Obj) -> bool { w.state().arr("workspaces").iter().any(|x| x.s("workspace_id") == t.at("link").s("workspace")) }
/// One housekeeping pass and the clean-up jobs it starts for this task.
pub fn cleanup_pass(w: &World, id: &str) -> usize {
    let _ = std::fs::remove_dir_all(tw_flow::store::files::data_dir().join("stamps"));
    tw_flow::runner::JOBS.with(|j| j.borrow_mut().clear());
    housekeep(w);
    let jobs: Vec<(String, String, Vec<String>)> = tw_flow::runner::JOBS.with(|j| std::mem::take(&mut *j.borrow_mut())).into_iter().filter(|(job, i, _)| job == "cleanup" && i == id).collect();
    for (_, _, extra) in &jobs { tw_flow::land::cleanup_job(id, if extra.iter().any(|e| e == "--merged") { "merged" } else { "always" }); }
    jobs.len()
}
/// The agent's program in the pane exits with `status`, as Tern reports it: the pane stays listed with its exit
/// recorded and no agent on it.
pub fn pane_exit(w: &World, pane: &str, status: i64) {
    let at = tw_flow::clock::now();
    w.patch(|s| {
        if let Some(p) = s["panes"].as_array_mut().and_then(|a| a.iter_mut().find(|p| p.s("pane_id") == pane)) {
            p["agent"] = Value::Null;
            p["exited"] = json!({ "status": status, "at": at });
        }
    });
}
/// The pane closes and leaves Tern (`tern close`).
pub fn pane_close(w: &World, pane: &str) { w.patch(|s| { if let Some(a) = s["panes"].as_array_mut() { a.retain(|p| p.s("pane_id") != pane); } }); }
/// The agent in this pane moves to `status`, then the hook looks at it.
pub fn set_status(w: &World, pane: &str, status: &str) {
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!(status); p["agent"]["seq"] = json!(seq); } } });
    tw_flow::hook::on_pane(&w.socket, pane);
}
pub fn on_pane(w: &World, pane: &str) { tw_flow::hook::on_pane(&w.socket, pane); }
/// A task made, delegated and taken through its agent's one commit, its check and its review: waiting for approval.
pub fn to_approval(w: &World, title: &str) -> String {
    let mut s = w.peer.script.borrow().clone();
    if !s.at("worker").is_array() { s["worker"] = json!([{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }]); }
    w.script(s);
    let id = w.add(title);
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    id
}
/// Like `settle`, for a task done several times at once: the housekeeping pass (which starts queued attempts and settles
/// finished ones) runs between the rounds.
pub fn settle_all(id: &str) -> Obj {
    for _ in 0..30 {
        drain_jobs();
        tw_flow::housekeeping::housekeeping(SOCKET, tw_flow::housekeeping::Force::Yes);
        if tw_flow::runner::JOBS.with(|j| j.borrow().is_empty()) { break; }
    }
    task(id)
}
pub fn kids(id: &str) -> Vec<Obj> { tw_flow::store::attempts::attempts_of(&task(id)) }
pub fn kid(id: &str, letter: &str) -> Obj { kids(id).into_iter().find(|c| c.s("letter") == letter).unwrap_or_default() }
pub fn step(n: i64) -> Value { json!({ "files": { "f.txt": format!("v{n}\n") }, "commit": format!("v{n}"), "note": format!("Did v{n}.") }) }
pub fn delegate_with(id: &str, asked: Value) -> Obj { tw_flow::actions::start::delegate(id, asked.as_object().cloned().unwrap_or_default().into_iter().collect()).unwrap_or_else(|e| panic!("delegate {id}: {}", e.msg)) }
/// A task at work for a limits test, with a passing reviewer script and its token counter armed.
pub fn limits_at_work(w: &World, settings: Value) -> String {
    w.script(json!({ "worker": vec![json!({ "status": "working" }); 6], "reviewer": [{ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } }] }));
    let id = w.add("Long work");
    delegate_with(&id, settings);
    assert_eq!(settle(&id).s("stage"), "working");
    tw_flow::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
    id
}
/// A world whose waits are short and whose agents are processes of their own that the board can end.
pub fn cut_world(waits: &str, settings: Value) -> World {
    let w = world_with(Opts { repo: true, settings, ..Default::default() });
    for (k, v) in [("TERN_WINGMAN_RETRY_MS", waits), ("TERN_WINGMAN_ENDED_MS", "0"), ("TERN_WINGMAN_QUIET_MS", "60")] { set(k, v); }
    w.patch(|s| s["pids"] = json!(true));
    w
}
/// The working agents started, by program, in order (not the reviewers).
pub fn starts(w: &World) -> Vec<String> { w.state().arr("calls").iter().map(text).filter(|c| c.starts_with("agent start") && !regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).map(|c| c.split(' ').nth(4).unwrap_or("").to_string()).collect() }
/// Every call gh was asked, one per line.
pub fn gh_log(w: &World) -> String { w.gh.log.borrow().iter().map(|l| format!("{l}\n")).collect() }
pub fn calls(w: &World) -> Vec<String> { w.state().arr("calls").iter().map(text).collect() }
pub fn sleep_text(secs: u64) -> String { if cfg!(windows) { format!("ping {}", secs + 1) } else { format!("sleep {secs}") } }
/// A program that runs for `secs` seconds and does nothing: `sleep` on Unix, `ping` on Windows, which has no sleep.
pub fn sleeper(secs: u64) -> std::process::Command {
    #[cfg(unix)]
    { let mut c = std::process::Command::new("sleep"); c.arg(secs.to_string()); c }
    #[cfg(windows)]
    { let mut c = std::process::Command::new("ping"); c.args(["-n", &(secs + 1).to_string(), "127.0.0.1"]); c }
}
