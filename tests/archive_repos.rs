//! A repo's tasks archived in one go. `archive --done [--repo NAME]` archives only done tasks, of that repo or of every
//! repo, and says how many it left out and why (a pinned done task stays). `archive --repo NAME` archives the whole
//! project, and `restore --repo NAME` brings it back with its tasks as they were. (The board's own archive key on a
//! project's row is the board's screen: not ported here.)
use crate::common;
use common::*;
use serde_json::json;
use tern_wingman::cli::flags::parse;
use tw_flow::json::*;

/// Another machine's project, archived and restored from this board and from the shell (`--on`).

fn argv(args: &[&str]) -> Vec<String> { args.iter().map(|s| s.to_string()).collect() }
/// The command run in this process, in the world's repo: what --json prints and what a person reads.
fn run(w: &World, args: &[&str]) -> Result<(serde_json::Value, String), String> {
    let a = parse(&argv(args));
    let was = std::env::current_dir().unwrap();
    std::env::set_current_dir(&w.root).unwrap();
    let r = tern_wingman::cli::flags::refuse_unknown(&a.pos[0], &a).and_then(|_| tern_wingman::cli::tasks::command(&a.pos[0], &a));
    std::env::set_current_dir(was).unwrap();
    r.map_err(|e| e.msg)
}
fn said(w: &World, args: &[&str]) -> String { run(w, args).unwrap_or_else(|e| panic!("{args:?}: {e}")).1 }
fn archived(id: &str) -> bool { task(id).b("archivedAt") }
fn mark(id: &str, fields: serde_json::Value) { tw_flow::store::tasks::set(id, fields).unwrap(); }
fn done(id: &str) { mark(id, json!({ "state": "done", "stage": "done" })); }
/// A second repo the board knows, `side`, with one task.
fn side_task(w: &World, title: &str) -> String {
    let side = w.base.join("side");
    std::fs::create_dir_all(&side).unwrap();
    git(&side, &["init", "-q", "-b", "main"]);
    tw_flow::actions::filing::add(&side, title, Default::default()).unwrap().t("id")
}
/// In `proj`: two done tasks, a pinned done one, one at work, one waiting for an answer, one to do.
fn round(w: &World) -> [String; 6] {
    let ids = ["Done one", "Done two", "Pinned done", "Working", "Waiting", "To do"].map(|t| w.add(t));
    for id in &ids[..3] { done(id); }
    mark(&ids[2], json!({ "pinned": true }));
    mark(&ids[3], json!({ "state": "working", "stage": "progress" }));
    mark(&ids[4], json!({ "state": "blocked", "kind": "question", "stage": "asks", "msg": "Which one?" }));
    ids
}

#[test]
fn archive_done_archives_only_done_tasks_of_the_repo_then_of_every_repo_and_says_what_it_left_out() {
    let w = world();
    let ids = round(&w);
    let side = side_task(&w, "Side done");
    done(&side);
    let (json, text) = run(&w, &["archive", "--done", "--repo", "proj"]).unwrap();
    assert_eq!(text, "Archived 2 done tasks of proj. Left out: 1 done but pinned, 1 waiting, 1 working, 1 to do.");
    let mut got = strings(json.at("archived")); got.sort();
    assert_eq!(got, [ids[0].clone(), ids[1].clone()]);
    assert_eq!(json.at("left"), &json!({ "pinned": 1, "waiting": 1, "working": 1, "to do": 1 }));
    assert!(archived(&ids[0]) && archived(&ids[1]), "the done ones are archived");
    assert!(ids[2..].iter().all(|id| !archived(id)), "a pinned done task, one at work, one waiting and one to do stay");
    assert!(!archived(&side), "another repo's done task stays");
    // Again: nothing done is left there.
    assert_eq!(said(&w, &["archive", "--done", "--repo", "PRJ"]), "No done tasks to archive in proj. Left out: 1 done but pinned, 1 waiting, 1 working, 1 to do.");
    // Without --repo: every repo's.
    assert_eq!(said(&w, &["archive", "--done"]), "Archived 1 done task of every repo. Left out: 1 done but pinned, 1 waiting, 1 working, 1 to do.");
    assert!(archived(&side) && !archived(&ids[2]));
    // One task at a time works as before; the two do not mix.
    assert_eq!(said(&w, &["archive", "6"]), format!("{}: archived", ids[5]));
    for (args, why) in [(&["archive", "1", "--done"][..], "takes no id"), (&["archive", "2", "--repo", "proj"], "takes no id"),
        (&["archive", "--done", "--repo"], "--repo needs a repo's name"), (&["archive", "--done", "--repo", "nope"], r#"No repo "nope" on the board. Known: "#)] {
        let e = run(&w, args).expect_err(why);
        assert!(e.contains(why), "{args:?}: {e}");
    }
}

/// A task at work: an agent on it, in the middle of its turn.
fn at_work(w: &World, title: &str) -> String {
    w.script(json!({ "worker": [{ "status": "working", "after": 0, "then": { "note": "Done." } }] }));
    let id = w.add(title);
    delegate(&id); settle(&id);
    id
}
fn project_archived(repo: &str) -> bool { tw_flow::store::archived_repos::is_archived(repo) }

#[test]
fn a_whole_project_goes_to_the_archive_from_the_shell_and_comes_back_with_its_tasks_as_they_were() {
    let w = world();
    let ids = round(&w);
    let busy = at_work(&w, "At work");
    assert_eq!(task(&busy).s("stage"), "working", "{:?}", task(&busy));
    let before = w.add("Archived before"); tw_flow::actions::archive::archive(&before).unwrap();
    let side = side_task(&w, "Side to do");
    let auto = said(&w, &["automations", "add", "Nightly", "--prompt", "Look around.", "--schedule", "every 2h"]);
    assert!(auto.contains("Nightly"), "{auto}");
    let (json, text) = run(&w, &["archive", "--repo", "PRJ"]).unwrap();
    assert_eq!(text, format!("Archived proj and its 7 tasks. Stopped first: {busy}. Its automation is turned off."));
    let mut got = strings(json.at("archived")); got.sort();
    let mut all: Vec<String> = ids.iter().cloned().chain([busy.clone()]).collect(); all.sort();
    assert_eq!(got, all, "every task on the board, the pinned one too; not the one archived before");
    assert!(all.iter().all(|id| archived(id)) && !archived(&side), "another repo's task stays");
    assert_eq!(task(&busy).s("stage"), "stopped");
    assert!(project_archived("proj"));
    assert!(!tw_flow::store::automations::automations()[0].b("on"), "its automation is off while it is archived");
    // Nothing new goes into it, and it is not archived twice.
    let e = tw_flow::actions::filing::add(&w.root, "Another", Default::default()).unwrap_err().msg;
    assert_eq!(e, "proj is archived. tern-wingman restore --repo proj brings it back, with its tasks.");
    assert_eq!(run(&w, &["archive", "--repo", "proj"]).unwrap_err(), "proj is archived already.");
    let co = tw_flow::coordinator::co::Co::project(&w.socket, "proj");
    assert!(tw_flow::coordinator::requests::restart(co).unwrap_err().msg.contains("proj is archived."), "its coordinator stays stopped");
    // Back from the shell: every task as it was, the one stopped then still stopped, the one archived before still archived.
    let (json, text) = run(&w, &["restore", "--repo", "proj"]).unwrap();
    assert_eq!(text, format!("Restored proj and its 7 tasks. Stopped when it was archived, and still: {busy}. Its automation is on again."));
    assert_eq!(strings(json.at("restored")).len(), 7);
    assert!(all.iter().all(|id| !archived(id)) && archived(&before) && !project_archived("proj"));
    assert_eq!(task(&ids[5]).s("stage"), "todo"); assert_eq!(task(&ids[0]).s("state"), "done"); assert!(task(&ids[2]).b("pinned"));
    assert_eq!(task(&ids[4]).s("kind"), "question");
    assert!(tw_flow::store::automations::automations()[0].b("on"));
    assert_eq!(run(&w, &["restore", "--repo", "proj"]).unwrap_err(), "proj is not archived.");
    for (args, why) in [(&["restore", "1", "--repo", "proj"][..], "takes no id"), (&["restore", "--repo"], "--repo needs a repo's name"), (&["archive", "--repo", "nope"], r#"No repo "nope" on the board."#)] {
        let e = run(&w, args).expect_err(why);
        assert!(e.contains(why), "{args:?}: {e}");
    }
}

