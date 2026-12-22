//! `tern-wingman serve`: the one process of this home that the Tern plugin starts and talks to over its stdin and stdout
//! (the wire is core/tern/wire.rs). It does three things at once: it is the board (the state and `update` of board/, drawn
//! by view/ as Tern's nodes and sent to the plugin's board block), it is the keeper (the finish line's tick, once a
//! second), and it is the board's way to Tern (every pane op of the flow, from here and from detached runners through the
//! relay, goes to the plugin over this wire). It ends when the plugin's side closes (the daemon stopped or the plugin
//! reloaded), so there is never an orphan. One `serve` runs per home: a second says so and ends.
use crate::board::data::{load, Data, Wants};
use crate::board::job::{run as run_job, Done};
use crate::board::state::{Ctx, State};
use crate::board::update::{update, Effect, Event};
use crate::json::*;
use crate::view::{input, summary, view};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;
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
enum Msg { In(In), Bad(String), Eof, Tick, Done(Done), Loaded(Box<Data>) }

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
fn looping(link: &Arc<Link>, tx: &Sender<Msg>, rx: &Receiver<Msg>, o: &Opts) -> i32 {
    let ending = Arc::new(AtomicBool::new(false));
    let (loading, session) = (Arc::new(AtomicBool::new(false)), cli::current_session());
    let beat = |ending: Arc<AtomicBool>, tx: Sender<Msg>, ms: u64| std::thread::spawn(move || { while !ending.load(Ordering::SeqCst) { std::thread::sleep(Duration::from_millis(ms)); if tx.send(Msg::Tick).is_err() { break; } } });
    beat(ending.clone(), tx.clone(), o.tick_ms);
    if o.keeper {
        let (e, s) = (ending.clone(), session.clone());
        let ms = o.tick_ms;
        std::thread::spawn(move || { while !e.load(Ordering::SeqCst) { let _ = tw_flow::keeper::tick_once(&s); std::thread::sleep(Duration::from_millis(ms)); } });
    }
    let mut s = State::new(Ctx { cwd: std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default(), ..Default::default() }, Data::default());
    s.side = true; // beside the list, the selected row's card: a window has the room
    s.input.layout_width = 100;
    crate::board::prefs::restore(&mut s);
    let mut own_pane = String::new();
    let mut sent = Value::Null;
    let mut window = String::new();
    let read = |s: &State, loading: &Arc<AtomicBool>, tx: &Sender<Msg>| {
        if loading.swap(true, Ordering::SeqCst) { return; }
        let (wants, tx, loading) = (Wants { ids: vec![s.sel.clone()], cwd: s.ctx.cwd.clone(), ..Default::default() }, tx.clone(), loading.clone());
        std::thread::spawn(move || { let d = load(&wants); loading.store(false, Ordering::SeqCst); let _ = tx.send(Msg::Loaded(Box::new(d))); });
    };
    read(&s, &loading, tx);
    let code = loop {
        let Ok(m) = rx.recv_timeout(Duration::from_secs(60)).or_else(|e| if e == RecvTimeoutError::Timeout { Ok(Msg::Tick) } else { Err(e) }) else { break 0 };
        let mut events: Vec<Event> = vec![];
        let mut effects: Vec<Effect> = vec![];
        match m {
            Msg::Eof => break 0,
            Msg::Bad(e) => eprintln!("tern-wingman serve: a bad line from the plugin: {e}"),
            Msg::Tick => { ops::apply_relinks(); events.push(Event::Tick(tw_core::clock::now())); read(&s, &loading, tx); }
            Msg::Done(d) => events.push(Event::Done(d)),
            Msg::Loaded(d) => events.push(Event::Loaded(d)),
            Msg::In(In::Open { window: w, cwd, cols, pane, from, .. }) => {
                window = w; own_pane = pane.clone();
                if !cwd.is_empty() { s.ctx.cwd = cwd; }
                s.ctx.pane = from; s.ctx.own_pane = pane;
                if cols > 0 { s.input.layout_width = ((cols as usize).saturating_sub(8)).max(20); }
                sent = Value::Null;
            }
            Msg::In(In::Key { key, .. }) => { if let Some(t) = input::pasted(&key) { events.push(Event::Paste(t)); } else if let Some(p) = input::press(&key) { events.push(Event::Key(p)); } }
            Msg::In(In::Event { ev, .. }) => events.extend(input::from_event(&s, &ev)),
            Msg::In(In::Signal { name, data }) => { if let Some(pane) = ops::signal(&name, &data) { let sess = session.clone(); std::thread::spawn(move || tw_flow::hook::on_pane(&sess, &pane)); } }
            Msg::In(In::Message { data }) => effects.extend(from_message(&mut s, &data)),
            Msg::In(In::Hello { .. }) | Msg::In(In::Res { .. }) => {}
        }
        for ev in events { effects.extend(update(&mut s, ev)); }
        for fx in effects {
            match fx {
                Effect::Run(job) => { let tx = tx.clone(); std::thread::spawn(move || { let _ = tx.send(Msg::Done(run_job(job))); }); }
                Effect::Load => read(&s, &loading, tx),
                Effect::Save => crate::board::prefs::save(&s),
                // Closing the board closes its own pane: the work goes on in this process, which the plugin keeps.
                Effect::Close => { if !own_pane.is_empty() { let (l, p) = (link.clone(), own_pane.clone()); std::thread::spawn(move || { let _ = l.request("block.exit", &json!({ "pane": p })); }); } }
                // The rest are of a terminal and a popup: Tern's block has neither.
                _ => {}
            }
        }
        let now = view(&s);
        if now != sent { let (title, status) = summary(&s); if link.send_line(&wire::view_line(&now, &title, &status)).is_err() { break 0; } sent = now; }
    };
    let _ = &window;
    ending.store(true, Ordering::SeqCst);
    code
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
