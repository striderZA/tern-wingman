//! A clean-up put off because its space is in use says what keeps it: a turn in its agent's terminal, an agent Tern
//! does not answer for, a process beside the agent that is not its helper (by name, and why), or another of its panes.
//! A helper wired to the agent keeps nothing, nor does what it runs; `details` lists every thing.
use crate::common;
use common::*;
use serde_json::{json, Value};
use tw_flow::json::*;

/// What a clean-up ends before the worktree goes (a dev server handed to init), and what it names for you to end.
mod procs;

fn kept(t: &Obj) -> String { t.arr("kept").first().map(text).unwrap_or_default() }
fn pane(w: &World, id: &str, f: impl FnOnce(&mut Value)) { w.patch(|s| { let p = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == id).unwrap(); f(p); }); }
/// A task approved and merged once `before` did something to its space: the task as it then is.
fn merged(w: &World, n: &str, before: impl FnOnce(&Obj)) -> Obj {
    w.script(json!({ "worker": [{ "files": { format!("{n}.txt"): "x\n" }, "commit": n, "note": "Did it." }] }));
    let id = w.add(&format!("Task {n}"));
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
    before(&t);
    tw_flow::actions::finish_line::approve(&id, None, false).unwrap();
    let c = settle(&id);
    assert_eq!(c.s("stage"), "done", "{}", c.at("failure"));
    c
}

#[test]
fn a_process_beside_the_agent_is_named_with_why_it_keeps_the_space_and_a_helper_wired_to_the_agent_keeps_nothing() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    // Tern does not say what runs beside its agent (pane.process is unsupported_op), so no command line is named for
    // the processes beside the agent: the agent's own pane is then not kept for them (approval checks it only at rest).
    // The one thing the board can say is the words of a process beside the agent in a turn: see the next test.
    // an MCP server wired to the agent is part of it: nothing is kept
    let t = merged(&w, "helper", |t| pane(&w, t.at("link").s("pane"), |p| p["helper"] = json!(true)));
    assert!(!t.b("kept") && t.b("cleaned"), "{}", kept(&t));
    // and so is what it runs under it in a group of its own (a language server's telemetry, #399)
    let t = merged(&w, "lsp", |t| pane(&w, t.at("link").s("pane"), |p| p["helper"] = json!("lsp")));
    assert!(!t.b("kept") && t.b("cleaned"), "{}", kept(&t));
    // and a language server the agent started in a group of its own, wired to it all the same
    let t = merged(&w, "own", |t| pane(&w, t.at("link").s("pane"), |p| p["helper"] = json!("own")));
    assert!(!t.b("kept") && t.b("cleaned"), "{}", kept(&t));
}

#[test]
fn a_turn_an_agent_herdr_cannot_place_and_another_pane_each_give_their_words_and_details_lists_every_thing() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    let status = |t: &Obj, st: &str| w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); let p = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == t.at("link").s("pane")).unwrap(); p["agent"]["status"] = json!(st); p["agent"]["seq"] = json!(seq); });
    let t = merged(&w, "turn", |t| status(t, "working"));
    assert!(kept(&t).ends_with("(its space is in use: a turn in its agent's terminal)"), "{}", kept(&t));
    let t = merged(&w, "unsure", |t| status(t, "unknown"));
    assert!(kept(&t).contains("(its space is in use: Tern cannot tell whether its agent works, and its screen"), "{}", kept(&t));
    // a command of yours in a pane you split off in its space
    let t = merged(&w, "split", |t| { let mine = tw_flow::tern::api::Tern::new(None).pane_split(t.at("link").s("pane"), t.s("worktree"), "right", &[]).unwrap().at("pane").t("pane_id"); pane(&w, &mine, |p| p["busy"] = json!(true)); });
    // Tern does not say what runs in a pane (pane.process is unsupported_op): the pane is in use, and says so
    assert!(kept(&t).ends_with("(its space is in use in another of its panes: Tern does not say what runs in it)"), "{}", kept(&t));
    let d = tw_flow::actions::finish_line::details(t.s("id")).unwrap();
    assert_eq!(d.at("inUse"), &json!(["in another of its panes: Tern does not say what runs in it"]));
    assert_eq!(d.at("kept"), t.at("kept"));
    // Tern does not answer for its agent
    w.script(json!({ "worker": [{ "files": { "q.txt": "x\n" }, "commit": "q", "note": "Did it." }] }));
    let q = w.add("Unanswered");
    delegate(&q);
    assert_eq!(settle(&q).s("stage"), "approval");
    tw_flow::store::tasks::update(&q, |c| { c.put("stage", "done"); Ok(tw_flow::store::tasks::Change::Write) }).unwrap();
    w.patch(|s| s["agentGetFails"] = json!(true));
    tw_flow::land::cleanup_job(&q, "merged");
    w.patch(|s| s["agentGetFails"] = json!(false));
    assert!(kept(&task(&q)).ends_with("(its space is in use: Tern does not answer for its agent)"), "{}", kept(&task(&q)));
}

#[test]
fn the_line_names_the_first_thing_and_how_many_more_details_has_them_all() {
    use tw_flow::land::in_use::InUse;
    let u = InUse { ctx: "beside its agent", what: vec!["node …/a.js (pid 5) streams to the terminal".into(), "tsserver (pid 6) is not wired to its agent".into(), "x (pid 7) runs in a group of its own".into()] };
    assert_eq!(u.line("p/7"), "its space is in use beside its agent: node …/a.js (pid 5) streams to the terminal; and 2 more (tern-wingman details p/7)");
    assert_eq!(u.all()[1], "beside its agent: tsserver (pid 6) is not wired to its agent");
    assert_eq!(tw_flow::tern::busy::short(&["/usr/local/bin/node".into(), "--max-old-space-size=4096".into(), "/home/me/.npm/_npx/1/node_modules/tsserver/lib/server.js".into()]), "node …/server.js");
    assert_eq!(tw_flow::tern::busy::short(&["uv".into(), "tool".into(), "uvx".into()]), "uv tool");
}
