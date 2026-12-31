//! `tern-wingman serve`: the one process of this home that the Tern plugin starts and talks to over its stdin and stdout
//! (the wire is core/tern/wire.rs). It does three things at once: it is the board (the state and `update` of board/, drawn
//! by view/ as Tern's nodes and sent to the plugin's board block), it is the keeper (the finish line's tick, once a
//! second), and it is the board's way to Tern (every pane op of the flow, from here and from detached runners through the
//! relay, goes to the plugin over this wire). It ends when the plugin's side closes (the daemon stopped or the plugin
//! reloaded), so there is never an orphan. One `serve` runs per home: a second says so and ends.
use crate::board::data::{load, Data, Wants};
use crate::board::job::{run as run_job, Done};
use crate::board::state::{Ctx, State};
use crate::board::update::link::{file_url, viewer, Viewer};
use crate::board::update::{update, Effect, Event};
use crate::json::*;
use crate::view::{input, summary, view};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tw_core::tern::{cli, link::Link, ops, relay, wire::{self, In}};

pub struct Opts {
    /// This binary's version, told to the plugin in the handshake.
    pub binary: String,
    /// How often the beat is: the board's tick, a read of the tasks, the keeper's pass.
    pub tick_ms: u64,
    /// Run the keeper's pass (housekeeping: the finish line, pull requests, limits) on the beat.
    pub keeper: bool,
    /// Listen for the board's other processes (detached runners, `exec`) and write `serve.json`.
    pub relay: bool,
}
enum Msg { In(In), Bad(String), Eof, Tick, Done(String, Done), Loaded(String, Box<Data>) }
fn reader(input: impl Read + Send + 'static, tx: Sender<Msg>, link: Arc<Link>) {
    std::thread::spawn(move || {
        for line in BufReader::new(input).lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() { continue; }
            match wire::parse_in(&line) {
                // An answer goes straight to whoever waits, never through the loop: the loop may be waiting on that very answer.
                Ok(In::Res { id, result }) => { link.resolve(id, result); }
                Ok(m) => { if tx.send(Msg::In(m)).is_err() { break; } }
                Err(e) => { if tx.send(Msg::Bad(e)).is_err() { break; } }
            }
        }
        link.close("the plugin closed the wire");
        let _ = tx.send(Msg::Eof);
    });
}
/// Runs until the plugin's side ends. Returns the exit status: 0 for a wire that closed, 2 for a plugin of another
/// protocol, 3 when another `serve` has this home.
pub fn run(input: impl Read + Send + 'static, output: impl Write + Send + 'static, o: &Opts) -> i32 {
    let link = Arc::new(Link::new(Box::new(output)));
    let (tx, rx) = channel();
    reader(input, tx.clone(), link.clone());
    let hello = match rx.recv_timeout(Duration::from_secs(10)) { Ok(Msg::In(m)) => m, _ => { let _ = link.send_line(&wire::refuse("no hello from the plugin")); return 2 } };
    let line = match wire::answer_hello(&hello, &o.binary) { Ok(line) => line, Err(why) => { let _ = link.send_line(&wire::refuse(&why)); return 2 } };
    let Ok(_lock) = tw_core::store::files::hold_lock("serve", 0) else { let _ = link.send_line(&wire::refuse("another tern-wingman serve has this home")); return 3 };
    cli::install(link.clone());
    ops::mark_serve_start();
    ops::apply_relinks(); // a pane Tern restored before serve was up
    if o.relay { let _ = relay::serve(link.clone()); }
    // The hello is sent last: once the plugin has it, serve is ready (the lock is held, ops and the relay answer).
    let _ = link.send_line(&line);
    let code = looping(&link, &tx, &rx, o);
    link.close("serve ended");
    cli::uninstall();
    if o.relay { relay::stop(); }
    code
}
/// One board block: its own state (so its own repo, selection, draft and layer), and what was last sent for it.
struct Board { s: State, sent: Value, loading: Arc<AtomicBool> }
fn new_board() -> Board {
    let mut s = State::new(Ctx { cwd: std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default(), ..Default::default() }, Data::default());
    s.side = true; // beside the list, the selected row's card: a window has the room
    s.input.layout_width = 100;
    crate::board::prefs::restore(&mut s);
    Board { s, sent: Value::Null, loading: Arc::new(AtomicBool::new(false)) }
}
/// The text of an OSC 52 clipboard write in what the board wrote, if there is one (the other codes are for a terminal's title bar).
fn copied(seq: &str) -> Option<String> {
    let at = seq.find("\x1b]52;c;")? + "\x1b]52;c;".len();
    let end = seq[at..].find('\x07')? + at;
    String::from_utf8(crate::util::unbase64(&seq[at..end])?).ok()
}
/// A report of a task on this machine, shown by Tern (`show.file`: a browser block for HTML, a file block for the rest),
/// on a thread, as a job's answer comes back: the board's message follows what Tern did.
fn show_report(link: &Arc<Link>, tx: &Sender<Msg>, pane: &str, path: String, what: String) {
    let (link, tx, pane) = (link.clone(), tx.clone(), pane.to_string());
    std::thread::spawn(move || {
        let exists = std::path::Path::new(&path).is_file();
        let done = deliver(&pane, &path, &what, exists,
            |p| link.request_for("show.file", &p, 15000).map(|_| ()).map_err(|e| e.message),
            |text| link.request("clipboard.copy", &json!({ "pane": pane, "text": text })).map(|_| ()).map_err(|e| e.message));
        let _ = tx.send(Msg::Done(pane, done));
    });
}
/// What the board says of a report: shown by Tern (nothing to say), else its link copied and the reason in yellow, or
/// red when the copy failed too. A missing file is not asked of Tern. `show` and `copy` are Tern's requests.
fn deliver(pane: &str, path: &str, what: &str, exists: bool,
    show: impl FnOnce(Value) -> Result<(), String>, copy: impl FnOnce(&str) -> Result<(), String>) -> Done {
    let why = if !exists { format!("Its {what} is not on this machine any more") } else {
        let params = json!({ "pane": pane, "path": path, "html": viewer(path) == Viewer::Browser, "url": file_url(path) });
        match show(params) {
            Ok(()) => return Done::default(),
            Err(e) => format!("Tern could not show its {what} ({e})"),
        }
    };
    match copy(path) {
        Ok(()) => Done::say(format!("{why}: copied its link instead. {path}"), crate::shown::ink::Ink::Yellow),
        Err(e) => Done::fail(format!("{why}, and its link could not be copied either ({e}). {path}")),
    }
}
/// The width a text box wraps at, from the block's width in cells (the board's side margins are off it).
fn wrap_width(cols: i64) -> usize { (cols.max(0) as usize).saturating_sub(8).max(20) }
fn read(pane: &str, b: &Board, tx: &Sender<Msg>) {
    if b.loading.swap(true, Ordering::SeqCst) { return; }
    let (wants, tx, loading, pane) = (Wants { ids: vec![b.s.sel.clone()], cwd: b.s.ctx.cwd.clone(), ..Default::default() }, tx.clone(), b.loading.clone(), pane.to_string());
    std::thread::spawn(move || { let d = load(&wants); loading.store(false, Ordering::SeqCst); let _ = tx.send(Msg::Loaded(pane, Box::new(d))); });
}
/// Runs the events and effects of one board and sends its view when it changed. False when the wire is gone.
fn drive(pane: &str, b: &mut Board, events: Vec<Event>, mut effects: Vec<Effect>, link: &Arc<Link>, tx: &Sender<Msg>) -> bool {
    for ev in events { effects.extend(update(&mut b.s, ev)); }
    for fx in effects {
        match fx {
            Effect::Run(job) => { let (tx, pane) = (tx.clone(), pane.to_string()); std::thread::spawn(move || { let _ = tx.send(Msg::Done(pane, run_job(job))); }); }
            Effect::Load => read(pane, b, tx),
            Effect::Save => crate::board::prefs::save(&b.s),
            // Closing the board closes its own pane: the work goes on in this process, which the plugin keeps.
            Effect::Close => { if !pane.is_empty() { let (l, p) = (link.clone(), pane.to_string()); std::thread::spawn(move || { if let Err(e) = l.request("block.exit", &json!({ "pane": p })) { eprintln!("tern-wingman serve: the board's pane did not close: {e:?}"); } }); } }
            // The board copies with the terminal's clipboard code; Tern's block copies with the plugin: the text goes there.
            Effect::Osc(seq) => if let Some(text) = copied(&seq) { if link.send_line(&wire::copy_line(pane, &text)).is_err() { return false; } },
            // The terminal bell has no terminal here: the plugin shows a toast on the block.
            Effect::Bell => { if link.send_line(&wire::bell_line(pane)).is_err() { return false; } }
            // A report on this machine is shown by Tern's own viewer, or its link is copied and the board says why.
            Effect::Show { path, what } => show_report(link, tx, pane, path, what),
            // The rest are of a terminal and a popup: Tern's block has neither.
            _ => {}
        }
    }
    let now = view(&b.s);
    if now != b.sent { let (title, status) = summary(&b.s); if link.send_line(&wire::view_line(pane, &now, &title, &status)).is_err() { return false; } b.sent = now; }
    true
}
fn looping(link: &Arc<Link>, tx: &Sender<Msg>, rx: &Receiver<Msg>, o: &Opts) -> i32 {
    let ending = Arc::new(AtomicBool::new(false));
    let session = cli::current_session();
    let beat = |ending: Arc<AtomicBool>, tx: Sender<Msg>, ms: u64| std::thread::spawn(move || { while !ending.load(Ordering::SeqCst) { std::thread::sleep(Duration::from_millis(ms)); if tx.send(Msg::Tick).is_err() { break; } } });
    beat(ending.clone(), tx.clone(), o.tick_ms);
    if o.keeper {
        let (e, s) = (ending.clone(), session.clone());
        let ms = o.tick_ms;
        std::thread::spawn(move || { while !e.load(Ordering::SeqCst) { let _ = tw_flow::keeper::tick_once(&s); std::thread::sleep(Duration::from_millis(ms)); } });
    }
    // One state per board block (a block's pane is its key): two boards beside two repos never share a repo or a draft.
    let mut boards: HashMap<String, Board> = HashMap::new();
    let mut sent_sidebar = Value::Null;
    // Each agent tab's mark as it was last asked of the window (by its Tern pane number): asked once, not on every beat.
    let marks: Marks = Arc::new(Mutex::new(HashMap::new()));
    let renames = spawn_renamer(link.clone(), marks.clone());
    // When the window half last beat: Tern's live states are shown only while one is there to hear them.
    let mut window_heard: Option<Instant> = None;
    let prune_at = Instant::now() + Duration::from_millis(ops::pane_grace_ms());
    let mut pruned = false;
    let code = 'run: loop {
        let Ok(m) = rx.recv_timeout(Duration::from_secs(60)).or_else(|e| if e == RecvTimeoutError::Timeout { Ok(Msg::Tick) } else { Err(e) }) else { break 0 };
        // What changed the tasks or the boards: the repo sidebar is sent again then, when its data moved.
        // A Tern state that changed is sent at once; the window's beat only says the window is there.
        let refresh = matches!(m, Msg::Tick | Msg::Loaded(..) | Msg::Done(..) | Msg::In(In::Open { .. }) | Msg::In(In::Close { .. }))
            || matches!(&m, Msg::In(In::Signal { name, .. }) if name != "window");
        // What each board is told this turn: its events and effects.
        let mut todo: Vec<(String, Vec<Event>, Vec<Effect>)> = vec![];
        match m {
            Msg::Eof => break 0,
            Msg::Bad(e) => eprintln!("tern-wingman serve: a bad line from the plugin: {e}"),
            Msg::Tick => {
                if !pruned && window_heard.is_some() && boards.is_empty() && Instant::now() >= prune_at {
                    pruned = true;
                    let l = link.clone();
                    std::thread::spawn(move || { let _ = ops::prune_unlisted(&l); });
                }
                ops::apply_relinks(); for (p, b) in &boards { read(p, b, tx); todo.push((p.clone(), vec![Event::Tick(tw_core::clock::now())], vec![])); }
            }
            Msg::Done(p, d) => todo.push((p, vec![Event::Done(d)], vec![])),
            Msg::Loaded(p, d) => todo.push((p, vec![Event::Loaded(d)], vec![])),
            Msg::In(In::Open { cwd, cols, pane, from, .. }) => {
                let b = boards.entry(pane.clone()).or_insert_with(new_board);
                if !cwd.is_empty() { b.s.ctx.cwd = cwd; }
                b.s.ctx.pane = from; b.s.ctx.own_pane = pane.clone();
                if cols > 0 { b.s.input.layout_width = wrap_width(cols); }
                b.sent = Value::Null;
                read(&pane, b, tx);
                todo.push((pane, vec![], vec![]));
            }
            Msg::In(In::Resize { pane, cols }) => { if let Some(b) = boards.get_mut(&pane) { if cols > 0 { b.s.input.layout_width = wrap_width(cols); todo.push((pane, vec![], vec![])); } } }
            Msg::In(In::Close { pane }) => { boards.remove(&pane); }
            Msg::In(In::Key { key, pane, .. }) => { if let Some(t) = input::pasted(&key) { todo.push((pane, vec![Event::Paste(t)], vec![])); } else if let Some(p) = input::press(&key) { todo.push((pane, vec![Event::Key(p)], vec![])); } }
            Msg::In(In::Event { ev, pane, .. }) => { if let Some(b) = boards.get(&pane) { let events = input::from_event(&b.s, &ev); todo.push((pane, events, vec![])); } }
            Msg::In(In::Signal { name, data }) => {
                if name == "window" {
                    // A window back after a gap missed the states Tern changed meanwhile: none of them is shown any more.
                    let now = Instant::now();
                    if !window_fresh(window_heard, now) { ops::forget_live(); }
                    window_heard = Some(now);
                }
                else if let Some(pane) = ops::signal(&name, &data) { let sess = session.clone(); std::thread::spawn(move || tw_flow::hook::on_pane(&sess, &pane)); }
            }
            Msg::In(In::Message { data }) if data.s("op") == "open_coordinator" => {
                // The plugin's command: go into the Coordinator's agent (started first when it is not running), from anywhere in Tern.
                let co = tw_flow::coordinator::co::Co::top(&session);
                std::thread::spawn(move || { if let Err(e) = tw_flow::coordinator::look::go_in(&co, 30000) { eprintln!("tern-wingman serve: the Coordinator was not opened: {}", e.msg); } });
            }
            Msg::In(In::Message { data }) => { for (p, b) in boards.iter_mut() { let fx = from_message(&mut b.s, &data); if !fx.is_empty() { todo.push((p.clone(), vec![], fx)); break; } } }
            Msg::In(In::Hello { .. }) | Msg::In(In::Res { .. }) => {}
        }
        for (p, events, effects) in todo {
            let Some(b) = boards.get_mut(&p) else { continue };
            if !drive(&p, b, events, effects, link, tx) { break 'run 0; }
        }
        if refresh && !push_sidebar(link, &boards, &mut sent_sidebar, window_fresh(window_heard, Instant::now())) { break 'run 0; }
        if refresh { push_titles(&renames, &marks, &boards, window_fresh(window_heard, Instant::now())); }
    };
    ending.store(true, Ordering::SeqCst);
    code
}
/// The window half beats every 2 seconds while it is open: a beat older than this means no window is there to hear Tern.
const WINDOW_BEAT_MAX: Duration = Duration::from_secs(10);
fn window_fresh(heard: Option<Instant>, now: Instant) -> bool { heard.is_some_and(|t| now.saturating_duration_since(t) < WINDOW_BEAT_MAX) }
/// The repo sidebar's data (view/sidebar.rs), with each agent's Tern pane number and live omp state as this home's registry
/// has them. A live state is given only for an open tab while the window is there (`window_fresh`); otherwise it is none.
/// Its rows are a loaded board's tasks when a board is open, else this home's tasks read now, so the sidebar stands without a
/// board. Sent only when it differs from what was last sent. False when the wire is gone.
fn push_sidebar(link: &Arc<Link>, boards: &HashMap<String, Board>, sent: &mut Value, window_fresh: bool) -> bool {
    let reg = tw_core::tern::reg::Reg::load();
    let live = |stable: &str| {
        let p = reg.pane(stable);
        let pane = p.map(|p| p.s("real").to_string()).filter(|r| !r.is_empty());
        let omp = if window_fresh && pane.is_some() { crate::view::sidebar::omp_word(p.map(|p| p.at("agent").s("live")).unwrap_or("")) } else { None };
        crate::view::sidebar::Live { pane, omp }
    };
    let repos = match boards.values().find(|b| b.s.data.loaded) {
        Some(b) => crate::view::sidebar::projection(b.s.data.items.iter().map(|r| &**r), live),
        None => {
            let rows = crate::shown::states::rows(false);
            crate::view::sidebar::projection(rows.iter(), live)
        }
    };
    let data = json!({ "repos": repos });
    if data == *sent { return true; }
    *sent = data.clone();
    link.send_line(&wire::sidebar_line(&data)).is_ok()
}
/// The title last asked of an agent tab, and where that ask stands: queued, done, or failed at a time.
#[derive(Clone)]
enum Ask { Queued(String), Done(String), Failed(String, Instant) }
impl Ask { fn title(&self) -> &str { match self { Ask::Queued(t) | Ask::Done(t) | Ask::Failed(t, _) => t } } }
type Marks = Arc<Mutex<HashMap<String, Ask>>>;
/// How long a rename that failed waits before it is asked again: a tab that is gone is not asked on every beat.
const RETRY_AFTER: Duration = Duration::from_secs(5);
/// The one thread that asks the window to rename tabs, in the order the titles were decided. Each rename waits for the one
/// before it, so a late answer never overtakes a newer rename and a tab's last mark is the last one asked. The loop only
/// queues; it never waits for the window. The thread ends when the loop drops the sender.
fn spawn_renamer(link: Arc<Link>, marks: Marks) -> Sender<(String, String)> {
    let (tx, rx) = channel::<(String, String)>();
    std::thread::spawn(move || {
        for (real, title) in rx {
            let ok = ops::name_tab(&link, &real, &title).is_ok();
            let mut m = marks.lock().unwrap_or_else(|e| e.into_inner());
            // An answer for a title since replaced is stale: the newer rename decides the mark.
            if let Some(a) = m.get_mut(&real) {
                if a.title() == title { *a = if ok { Ask::Done(title) } else { Ask::Failed(title, Instant::now()) }; }
            }
        }
    });
    tx
}
/// Marks the tabs of the board's agents with their task's state (`view::sidebar::tab_titles`). A tab is asked when its title
/// changed, or when its last ask failed and `RETRY_AFTER` has passed; nothing is asked while no window is there to answer.
fn push_titles(renames: &Sender<(String, String)>, marks: &Marks, boards: &HashMap<String, Board>, window_fresh: bool) {
    if !window_fresh { return; }
    let reg = tw_core::tern::reg::Reg::load();
    // Only a tab the window named (layout.tab) with the board's own name, while it is open.
    let tab_of = |stable: &str| {
        let p = reg.pane(stable)?;
        let (real, name) = (p.s("real"), p.s("label"));
        (p.b("named") && !real.is_empty() && !name.is_empty()).then(|| (real.to_string(), name.to_string()))
    };
    let want = match boards.values().find(|b| b.s.data.loaded) {
        Some(b) => crate::view::sidebar::tab_titles(b.s.data.items.iter().map(|r| &**r), tab_of),
        None => crate::view::sidebar::tab_titles(crate::shown::states::rows(true).iter(), tab_of),
    };
    let mut applied = marks.lock().unwrap_or_else(|e| e.into_inner());
    // A tab that is no longer an agent's is forgotten, so a pane number Tern reuses is named again.
    applied.retain(|real, _| want.iter().any(|(w, _)| w == real));
    for (real, title) in want {
        let due = match applied.get(&real) {
            None => true,
            Some(a) if a.title() != title => true,
            Some(Ask::Failed(_, at)) => at.elapsed() >= RETRY_AFTER,
            Some(_) => false,
        };
        if due {
            applied.insert(real.clone(), Ask::Queued(title.clone()));
            let _ = renames.send((real, title));
        }
    }
}
/// What the window half asked: `approve_pane`, the focused agent's task is approved (it asks first, as the key does).
fn from_message(s: &mut State, data: &Value) -> Vec<Effect> {
    let mut fx = vec![];
    if data.s("op") != "approve_pane" { return fx; }
    let Some(stable) = tw_core::tern::reg::Reg::load().by_real(&data.t("pane")) else { return fx };
    let Some(r) = s.items.iter().find(|r| r.at("link").s("pane") == stable && !r.b("archivedAt")).cloned() else { return fx };
    s.menu = None; s.sel = r.t("id");
    crate::board::update::list::relist(s);
    crate::board::update::actions::yes(s, &r, &mut fx);
    fx
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_window_counts_as_there_only_for_ten_seconds_after_its_last_beat() {
        let now = Instant::now();
        assert!(!window_fresh(None, now), "no beat yet: no window");
        assert!(window_fresh(Some(now - Duration::from_secs(3)), now));
        assert!(!window_fresh(Some(now - Duration::from_secs(11)), now), "a window that stopped beating is not heard");
    }
    #[test]
    fn a_clipboard_write_is_found_among_the_other_codes_and_read_back() {
        let Effect::Osc(copy) = crate::board::update::link::copy("https://x.y/z é") else { panic!("copy is an Osc") };
        let seq = format!("\x1b]7501;state=clear:id=a\x1b\\{copy}");
        assert_eq!(copied(&seq).as_deref(), Some("https://x.y/z é"));
        assert_eq!(copied("\x1b]7501;state=clear:id=a\x1b\\"), None);
    }
    use std::cell::Cell;
    fn no(_: Value) -> Result<(), String> { panic!("Tern is not asked for a missing file") }
    #[test]
    fn a_report_tern_shows_says_nothing_and_copies_nothing() {
        let copied = Cell::new(false);
        let d = deliver("5", r"C:\r\index.html", "report", true, |p| { assert_eq!(p["html"], json!(true)); assert_eq!(p["url"], json!("file:///C:/r/index.html")); Ok(()) }, |_| { copied.set(true); Ok(()) });
        assert!(d.flash.is_none() && d.ok && !copied.get(), "shown, nothing said: {:?}", d.flash);
    }
    #[test]
    fn a_markdown_report_goes_to_a_tab_viewer_with_its_native_path() {
        let copied = Cell::new(false);
        let d = deliver("5", r"C:\My Reports\report.md", "report", true, |p| { assert_eq!(p["html"], json!(false)); assert_eq!(p["path"], json!(r"C:\My Reports\report.md")); Ok(()) }, |_| { copied.set(true); Ok(()) });
        assert!(d.flash.is_none() && d.ok && !copied.get(), "shown, nothing said: {:?}", d.flash);
    }
    #[test]
    fn a_report_tern_cannot_show_is_copied_and_said_in_yellow() {
        let copied = Cell::new(String::new());
        let d = deliver("5", r"C:\My Reports\report.md", "report", true, |_| Err("no window has spoken to this plugin yet".into()), |t| { copied.set(t.to_string()); Ok(()) });
        let (text, ink) = d.flash.expect("the board says why");
        assert_eq!(ink, crate::shown::ink::Ink::Yellow);
        assert_eq!(text, r"Tern could not show its report (no window has spoken to this plugin yet): copied its link instead. C:\My Reports\report.md");
        assert_eq!(copied.take(), r"C:\My Reports\report.md");
        assert!(d.ok);
    }
    #[test]
    fn a_report_that_cannot_be_copied_either_is_an_error_not_silence() {
        let d = deliver("5", "/gone/report.html", "report", false, no, |_| Err("clipboard refused".into()));
        let (text, ink) = d.flash.expect("the error is said");
        assert_eq!(ink, crate::shown::ink::Ink::Red);
        assert!(!d.ok && text.starts_with("Its report is not on this machine any more, and its link could not be copied either (clipboard refused)"), "{text}");
    }
    #[test]
    fn a_missing_report_is_copied_and_said() {
        let copied = Cell::new(false);
        let d = deliver("5", "/gone/report.html", "report", false, no, |_| { copied.set(true); Ok(()) });
        assert!(copied.get() && d.ok);
        assert_eq!(d.flash.map(|f| f.0), Some("Its report is not on this machine any more: copied its link instead. /gone/report.html".to_string()));
    }
}
