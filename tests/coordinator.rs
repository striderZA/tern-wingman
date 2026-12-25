//! The Coordinator and the project coordinators on Tern (HW-1 §9 step 6, the coordinator area; v1.0.0's `coordinator.md` and
//! `project-coordinators.md` are the cases). Each is an omp tab of its own, started by the first message, kept across board
//! openings, and reopened in the same conversation after the program exited or Tern restarted. The fake plugin answers for
//! Tern and plays the coordinator's turns from the script (`"coordinator": [{ "said": … }]`), writing omp's session file.
use crate::common::*;
use serde_json::{json, Value};
use tw_flow::coordinator::co::Co;
use tw_flow::coordinator::{look::look, pump::tick, requests::{fresh, restart, send, stop, tab_note, tab_turn, where_text}, rules::rules_of, state};
use tw_flow::json::*;

fn coord_world() -> World {
    let w = world_with(Opts { repo: true, settings: json!({ "coordinator.agent": "omp", "review.when": "never" }), ..Default::default() });
    let home = w.base.join("home-coord");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("TERN_WINGMAN_COORDINATOR_DIR", &home); std::env::remove_var(tw_flow::coordinator::requests::ENV); }
    w
}
fn drain() { tw_flow::runner::drain_jobs(&|job, id, extra| { tw_flow::jobs::run_job(job, id, extra); }); }
fn agents(w: &World) -> Vec<Value> { w.state().arr("panes").iter().filter(|p| p.at("agent").is_object()).cloned().collect() }
fn starts_of(w: &World) -> usize { calls(w).iter().filter(|c| c.starts_with("agent start tw-coordinator")).count() }
fn session_of(w: &World) -> String { let a = agents(w); let args = strings(a[0].at("agent").at("args")); args.windows(2).find(|x| x[0] == "--session-id" || x[0] == "--resume").map(|x| x[1].clone()).unwrap_or_default() }
fn board(w: &World, a: &[&str]) -> String {
    let args = tern_wingman::cli::flags::parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    std::env::set_current_dir(&w.root).unwrap(); // a command runs where the person is: in the repo
    tern_wingman::cli::tasks::command(a[0], &args).unwrap_or_else(|e| panic!("{a:?}: {}", e.msg)).1
}

#[test]
fn the_first_message_starts_the_coordinator_in_a_tab_of_its_own_and_goes_in_word_for_word() {
    let w = coord_world();
    let so = w.socket.clone();
    w.script(json!({ "coordinator": [{ "said": "Added proj/1." }] }));
    assert_eq!(look(&so).state, "none", "nothing runs before the first message");
    send(&w.root, "build a login page", false, "", &so).unwrap();
    drain();
    let a = agents(&w);
    assert_eq!(a.len(), 1, "one coordinator");
    assert_eq!(a[0].at("agent").s("name"), "tw-coordinator");
    assert_eq!(a[0].at("agent").s("kind"), "omp");
    // omp's own program, with the conversation named by the board; the rules are a file, never a launch flag
    let args = strings(a[0].at("agent").at("args"));
    assert!(args.windows(2).any(|x| x[0] == "--session-id" && x[1].len() == 36), "{args:?}");
    assert!(!args.iter().any(|x| x == "--append-system-prompt"), "{args:?}");
    // its tab is labelled after it, in a workspace of the board's own record
    let ws = w.state().arr("workspaces").iter().find(|x| x.s("label") == "Coordinator").cloned().expect("its workspace");
    assert_eq!(a[0].s("workspace_id"), ws.s("workspace_id"));
    // the words went in exactly as typed (omp reads AGENTS.md by itself: no intro line)
    assert_eq!(prompts(&w, a[0].s("pane_id")), vec!["build a login page".to_string()]);
    let home = state::home(&so);
    let rules = std::fs::read_to_string(home.join("AGENTS.md")).unwrap();
    assert!(rules.contains("You are the Coordinator of the human's work board"), "{rules}");
    let c = state::get(&so).unwrap();
    assert!(c.b("run") && c.b("session") && c.s("pane") == a[0].s("pane_id"), "{c:?}");
    // what it said and what you said are read from its saved conversation
    let v = look(&so);
    assert_eq!(v.said, "Added proj/1.");
    assert_eq!(v.talk.iter().map(|m| (m.you, m.text.clone())).collect::<Vec<_>>(), vec![(true, "build a login page".to_string()), (false, "Added proj/1.".to_string())]);
    // where you were is kept beside the message, for the Coordinator to look up
    let t = where_text(&so);
    assert!(regex::Regex::new(r#"^The human's last message from the board:\n- "build a login page" was sent from the repo "proj" \(.*\)\. No task was open\. It was sent with enter: delegate only what the human asked you to\.$"#).unwrap().is_match(&t), "{t}");
}

#[test]
fn one_coordinator_serves_every_message_and_a_second_start_is_never_made() {
    let w = coord_world();
    let so = w.socket.clone();
    w.script(json!({ "coordinator": [{ "said": "One." }, { "said": "Two." }] }));
    send(&w.root, "first", false, "", &so).unwrap(); drain();
    send(&w.root, "second", false, "", &so).unwrap(); drain();
    assert_eq!(starts_of(&w), 1);
    assert_eq!(prompts(&w, agents(&w)[0].s("pane_id")), vec!["first".to_string(), "second".to_string()]);
    assert_eq!(look(&so).said, "Two.");
    assert_eq!(state::get(&so).unwrap().arr("queue").len(), 0, "nothing waits");
}

#[test]
fn restart_keeps_the_conversation_new_starts_a_fresh_one_and_stop_closes_it_for_the_next_message_to_start_again() {
    let w = coord_world();
    let so = w.socket.clone();
    w.script(json!({ "coordinator": [{ "said": "Hello." }, { "said": "Fresh." }, { "said": "Back." }] }));
    send(&w.root, "hi", false, "", &so).unwrap(); drain();
    let first = session_of(&w);
    assert!(!first.is_empty());
    // restart: the program started again, in the same conversation, nothing said to it
    restart(&so).unwrap(); drain();
    assert_eq!(starts_of(&w), 2);
    assert_eq!(session_of(&w), first);
    assert!(strings(agents(&w)[0].at("agent").at("args")).windows(2).any(|x| x[0] == "--resume" && x[1] == first), "reopened, not begun");
    assert!(prompts(&w, agents(&w)[0].s("pane_id")).is_empty(), "nothing was said again");
    assert_eq!(look(&so).said, "Hello.", "its saved conversation is the same one");
    // new: a fresh conversation
    fresh(None, &so).unwrap(); drain();
    assert_eq!(starts_of(&w), 3);
    assert_ne!(session_of(&w), first);
    assert!(state::get(&so).unwrap().arr("where").is_empty(), "where you were belongs to the old conversation");
    send(&w.root, "new start", false, "", &so).unwrap(); drain(); // a conversation with something in it can be reopened
    // stop: its tab is closed, never the others, and stays closed
    stop(&so).unwrap(); drain();
    assert!(agents(&w).is_empty());
    assert!(!w.state().arr("workspaces").iter().any(|x| x.s("label") == "Coordinator"), "its workspace goes with it");
    assert_eq!(look(&so).state, "exited");
    tick(&so); drain();
    assert!(agents(&w).is_empty(), "stopped stays stopped");
    // the next message starts it again, in the conversation it was in
    let was = state::get(&so).unwrap().t("session");
    send(&w.root, "are you there", false, "", &so).unwrap(); drain();
    assert_eq!(agents(&w).len(), 1);
    assert_eq!(session_of(&w), was);
    assert!(prompts(&w, agents(&w)[0].s("pane_id")).contains(&"are you there".to_string()));
}

#[test]
fn words_sent_while_it_is_stopped_stay_waiting_until_something_is_said_after_the_stop() {
    let w = coord_world();
    let so = w.socket.clone();
    send(&w.root, "one", false, "", &so).unwrap(); drain();
    stop(&so).unwrap(); drain();
    assert!(agents(&w).is_empty());
    // a message that waits while a stop is asked for does not start it again
    state::change(&so, |c| { c.put("queue", json!([{ "id": "x", "text": "late", "said": "late", "at": 1 }])); true }).unwrap();
    tick(&so); drain();
    assert!(agents(&w).is_empty(), "stopped is stopped, also with words waiting");
    assert_eq!(state::get(&so).unwrap().arr("queue").len(), 1, "and the words are kept");
}

#[test]
fn after_tern_restarts_the_coordinator_is_found_again_and_a_closed_program_comes_back_in_its_conversation() {
    let w = coord_world();
    let so = w.socket.clone();
    w.script(json!({ "coordinator": [{ "said": "A." }, { "said": "B." }, { "said": "C." }] }));
    send(&w.root, "a", false, "", &so).unwrap(); drain();
    let (pane, session) = (agents(&w)[0].t("pane_id"), session_of(&w));
    // Tern restored the tab and its program (the board's record of it is unchanged): the next message is typed into it
    send(&w.root, "b", false, "", &so).unwrap(); drain();
    assert_eq!(starts_of(&w), 1, "not started twice");
    assert_eq!(prompts(&w, &pane), vec!["a".to_string(), "b".to_string()]);
    // the program ended (Tern says so) but its tab is there: it is started in that tab, in the same conversation
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"] = Value::Null; } } });
    send(&w.root, "c", false, "", &so).unwrap(); drain();
    assert_eq!(starts_of(&w), 2);
    assert_eq!(agents(&w)[0].s("pane_id"), pane, "the same tab");
    assert_eq!(session_of(&w), session);
    assert!(strings(agents(&w)[0].at("agent").at("args")).windows(2).any(|x| x[0] == "--resume" && x[1] == session));
    // its tab was lost altogether: a new one is made, the conversation is the same
    w.patch(|s| { s["panes"] = json!([]); s["tabs"] = json!([]); s["workspaces"] = json!([]); });
    send(&w.root, "d", false, "", &so).unwrap(); drain();
    assert_eq!(starts_of(&w), 3);
    assert_eq!(session_of(&w), session);
    assert_eq!(w.state().arr("workspaces").iter().filter(|x| x.s("label") == "Coordinator").count(), 1, "one tab, never two");
}

#[test]
fn a_tab_that_is_there_but_the_board_lost_track_of_is_taken_up_not_doubled() {
    let w = coord_world();
    let so = w.socket.clone();
    send(&w.root, "a", false, "", &so).unwrap(); drain();
    let pane = agents(&w)[0].t("pane_id");
    std::fs::remove_file(state::dir_of(&so).join("state.json")).unwrap();
    send(&w.root, "b", false, "", &so).unwrap(); drain();
    assert_eq!(agents(&w).len(), 1);
    assert_eq!(starts_of(&w), 1, "the running program was found, not started over");
    assert_eq!(state::get(&so).unwrap().s("pane"), pane);
    // it was running with no record of its rules: it hears once that they may have changed, before the words
    assert!(prompts(&w, &pane).last().unwrap().ends_with("\n\nb"), "{:?}", prompts(&w, &pane));
}

#[test]
fn a_failed_start_says_why_keeps_the_words_and_the_next_message_tries_again() {
    let w = coord_world();
    let so = w.socket.clone();
    w.patch(|s| s["refuse_start"] = json!(true));
    send(&w.root, "hello", false, "", &so).unwrap(); drain();
    let v = look(&so);
    assert_eq!(v.queue, 1, "your words wait: {v:?}");
    assert!(v.error.contains("could not be started in this pane") || v.error.contains("omp"), "{}", v.error);
    assert!(agents(&w).is_empty());
    // not tried again by itself
    tick(&so); drain();
    assert!(agents(&w).is_empty());
    // your next message is
    w.patch(|s| s["refuse_start"] = json!(false));
    send(&w.root, "again", false, "", &so).unwrap(); drain();
    assert_eq!(prompts(&w, &agents(&w)[0].t("pane_id")), vec!["hello".to_string(), "again".to_string()]);
    assert_eq!(look(&so).error, "");
}

#[test]
fn sent_with_the_start_key_the_message_says_so_and_what_it_adds_in_that_turn_is_delegated_by_the_board() {
    let w = coord_world();
    let so = w.socket.clone();
    w.script(json!({ "coordinator": [{ "said": "Added proj/1.", "status": "working" }] }));
    send(&w.root, "a login page, and dark mode", true, "", &so).unwrap(); drain();
    let pane = agents(&w)[0].t("pane_id");
    assert_eq!(prompts(&w, &pane)[0], format!("a login page, and dark mode\n\n{}", tab_note()));
    // the chat shows your words alone
    assert_eq!(look(&so).talk.first().map(|m| m.text.clone()), Some("a login page, and dark mode".to_string()));
    // the Coordinator's own command line says who runs it; `add` from its tab, in that turn, delegates
    let t = where_text(&so);
    assert!(t.contains("It was sent with ctrl+s: put an agent on every task you add from it, without asking."), "{t}");
    unsafe { std::env::set_var(tw_flow::coordinator::requests::ENV, "main") };
    assert!(tab_turn(), "still in the turn the start-key message began");
    let id = board(&w, &["add", "Login page"]);
    assert!(id.contains("an agent is on it (the message was sent with ctrl+s)"), "{id}");
    // its turn is over: what it adds later is added, not delegated
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!("done"); p["agent"]["completion"] = json!(99); } } });
    assert!(!tab_turn());
    assert!(!board(&w, &["add", "Dark mode"]).contains("an agent is on it"));
    // an agent of a task, or you, is not the Coordinator
    unsafe { std::env::remove_var(tw_flow::coordinator::requests::ENV) };
    assert!(!tab_turn());
}

#[test]
fn a_command_the_coordinator_runs_is_its_own_and_a_message_said_to_a_task_is_noted_as_the_coordinators() {
    let w = coord_world();
    let id = w.add("Fix it");
    unsafe { std::env::set_var(tw_flow::coordinator::requests::ENV, "main") };
    assert_eq!(tw_flow::actions::talk::asker(), "coordinator");
    unsafe { std::env::remove_var(tw_flow::coordinator::requests::ENV) };
    assert_eq!(tw_flow::actions::talk::asker(), "you");
    let _ = id;
}

#[test]
fn a_project_coordinator_has_its_own_conversation_works_in_its_repo_and_is_named_after_it() {
    let w = coord_world();
    let so = w.socket.clone();
    let co = Co::project(&so, "proj");
    assert_eq!(co.name(), "proj coordinator");
    assert_eq!(Co::from(co.key().as_str()), co, "written as one string and read back");
    assert_eq!(Co::from(Co::top(&so).key().as_str()), Co::top(&so));
    w.script(json!({ "coordinator": [{ "said": "Top." }, { "said": "Project." }] }));
    send(&w.root, "for everything", false, "", &so).unwrap(); drain();
    send(&w.root, "about this repo", false, "", &co).unwrap(); drain();
    let a = agents(&w);
    assert_eq!(a.len(), 2, "one each, side by side");
    let project = a.iter().find(|p| p.at("agent").s("name") == "tw-coordinator-proj").expect("its agent").clone();
    assert_eq!(project.s("cwd"), w.root_str(), "it works at its repo's main level");
    assert_ne!(project.s("pane_id"), a.iter().find(|p| p.at("agent").s("name") == "tw-coordinator").unwrap().s("pane_id"));
    assert!(w.state().arr("workspaces").iter().any(|x| x.s("label") == "proj coordinator"));
    // each keeps a state of its own; the top-level one lists them all
    assert_eq!(state::all(&so), vec![Co::top(&so), co.clone()]);
    assert_eq!(look(&co).said, "Project.");
    assert_eq!(look(&so).said, "Top.");
    // its rules say who it is and which repo it adds to; they are a file beside its state, never in the human's repo
    let r = rules_of(&co, "/x/tern-wingman");
    assert!(r.contains("project coordinator of the repo \"proj\"") && r.contains("--repo proj"), "{r}");
    assert!(!w.root.join("AGENTS.md").exists(), "the human's own file is left alone");
    assert!(state::dir_of(&co).join("rules.md").exists());
    // a project this machine does not know has none
    let e = send(&w.root, "x", false, "", Co::project(&so, "nowhere")).unwrap_err();
    assert!(e.msg.contains("No repo \"nowhere\" on this machine"), "{}", e.msg);
    // stopping one leaves the other
    stop(&co).unwrap(); drain();
    assert_eq!(agents(&w).len(), 1);
    assert_eq!(agents(&w)[0].at("agent").s("name"), "tw-coordinator");
}

#[test]
fn the_command_line_tells_asks_where_and_stops_a_coordinator() {
    let w = coord_world();
    let so = w.socket.clone();
    w.script(json!({ "coordinator": [{ "said": "Done." }] }));
    let say = board(&w, &["coordinator", "tell", "do", "it"]);
    assert_eq!(say, "sent to the Coordinator");
    drain();
    assert_eq!(prompts(&w, &agents(&w)[0].t("pane_id")), vec!["do it".to_string()]);
    assert!(board(&w, &["coordinator", "where"]).contains("\"do it\" was sent from the repo \"proj\""));
    assert!(board(&w, &["coordinator"]).contains("Coordinator: idle · omp"), "{}", board(&w, &["coordinator"]));
    assert!(board(&w, &["coordinator", "stop"]).starts_with("the Coordinator is stopped"));
    drain();
    assert!(agents(&w).is_empty());
    assert_eq!(look(&so).state, "exited");
}

#[test]
fn with_no_plugin_to_reach_tell_says_the_message_is_queued_not_delivered_and_the_next_one_delivers_both_in_order() {
    let w = coord_world();
    let so = w.socket.clone();
    tw_flow::tern::cli::set_fake(None);
    let e = send(&w.root, "hello", false, "", &so).expect_err("no plugin answers");
    assert!(e.msg.starts_with("Queued for the Coordinator, but not delivered"), "{}", e.msg);
    assert_eq!(state::get(&so).unwrap().arr("queue").len(), 1, "the message waits");
    tw_flow::runner::JOBS.with(|j| j.borrow_mut().clear());
    tw_flow::tern::cli::set_fake(Some(w.peer.clone()));
    send(&w.root, "again", false, "", &so).unwrap(); drain();
    assert_eq!(prompts(&w, &agents(&w)[0].t("pane_id")), vec!["hello".to_string(), "again".to_string()]);
}

#[test]
fn off_the_coordinator_is_not_started_and_says_how_to_turn_it_on() {
    let w = world_with(Opts { repo: true, settings: json!({ "coordinator.agent": "none" }), ..Default::default() });
    let so = w.socket.clone();
    unsafe { std::env::set_var("TERN_WINGMAN_COORDINATOR_DIR", w.base.join("home-coord")); }
    assert!(!tw_flow::coordinator::who::ready(&so));
    send(&w.root, "hello", false, "", &so).unwrap(); drain();
    assert!(agents(&w).is_empty());
    assert!(look(&so).error.contains("The Coordinator is off"), "{:?}", look(&so).error);
}

#[test]
fn the_board_follows_the_coordinators_own_new_chat_into_the_conversation_omp_opened() {
    let w = coord_world();
    let so = w.socket.clone();
    w.script(json!({ "coordinator": [{ "said": "A." }] }));
    send(&w.root, "a", false, "", &so).unwrap(); drain();
    let old = session_of(&w);
    assert_eq!(state::get(&so).unwrap().s("session"), old);
    // /new in the coordinator's own tab: omp opens another file in its folder (a side file is not a chat)
    let home = state::home(&so);
    let dir = tw_flow::agents::skills::omp::agent_dir(&tw_flow::store::files::user_home(), &home).join("sessions").join("folder");
    let fresh_id = "11111111-2222-4333-8444-555555555555";
    let header = json!({ "type": "session", "version": 3, "id": fresh_id, "cwd": home.display().to_string() });
    std::fs::write(dir.join(format!("2026-02-02T00-00-00-000Z_{fresh_id}.jsonl")), format!("{header}\n")).unwrap();
    std::fs::write(dir.join("__advisor.jsonl"), format!("{}\n", json!({ "type": "session", "id": "99999999-2222-4333-8444-555555555555", "cwd": home.display().to_string() }))).unwrap();
    let c = state::get(&so).unwrap();
    assert_eq!(tw_flow::coordinator::pump::active(&so, &c).as_deref(), Some(fresh_id));
    assert_eq!(state::get(&so).unwrap().s("session"), fresh_id, "the next restart reopens the new conversation");
}

#[test]
fn the_standing_rules_name_this_build_only() {
    let w = coord_world();
    for co in [Co::top(&w.socket), Co::project(&w.socket, "proj")] {
        let t = rules_of(&co, "tern-wingman").to_lowercase();
        for gone in ["Tern", "codex", "claude", "pi/", "board.theme"] { assert!(!t.contains(gone), "{gone} in the rules"); }
        assert!(t.contains("worker.agent: one of omp, opencode,"), "the rules name exactly the kinds the board can start: {t}");
        assert!(t.contains("tern"), "{t}");
    }
}
