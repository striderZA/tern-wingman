//! The edges of a task's clean-up (crates/flow/src/leftovers.rs): a done task whose agent stays open
//! (`workspace.cleanup` off) loses its temporary files all the same; nothing is ever reached through a link in a temporary folder's place; and the build an approved plan starts
//! waits for room on a nearly full disk like any start.
use crate::common;
use common::*;
use tw_flow::json::json;
use tw_flow::json::*;


#[test]
// A symlink: on Windows one needs Developer Mode or an admin account, so this is Unix-only here.
#[cfg(unix)]
fn real_programs_a_link_in_a_temporary_folder_s_place_is_never_followed() {
    let w = world();
    let id = w.add("Linked");
    let t = task(&id);
    let tmp = tw_flow::temp::made(&t);
    // the task's folder replaced by a link to a folder of yours, with something of yours running in it
    let yours = w.base.join("home/projects/site");
    std::fs::create_dir_all(&yours).unwrap();
    std::fs::write(yours.join("index.html"), "mine\n").unwrap();
    let mut server = crate::common::sleeper(60).current_dir(&yours).spawn().unwrap();
    std::fs::remove_dir(&tmp).unwrap();
    tw_flow::sys::symlink(&yours, &tmp).unwrap();
    assert_eq!(tw_flow::leftovers::free(&t), 0);
    assert!(server.try_wait().unwrap().is_none(), "yours runs on");
    assert!(yours.join("index.html").exists());
    assert!(std::fs::symlink_metadata(&tmp).is_err(), "the link itself goes");
    // a link further up (the board's own folder of task folders) is not followed either
    let base = tw_flow::temp::board_base();
    std::fs::rename(&base, w.base.join("moved")).unwrap();
    tw_flow::sys::symlink(&yours, &base).unwrap();
    let inside = base.join(tw_flow::temp::name_of(&t));
    std::fs::create_dir_all(yours.join(inside.file_name().unwrap())).unwrap();
    assert!(!tw_flow::leftovers::removable(&inside));
    assert_eq!(tw_flow::leftovers::free(&t), 0);
    assert!(yours.join(inside.file_name().unwrap()).exists() && server.try_wait().unwrap().is_none());
    // and the sweep, for a done task with such a link, stops nothing of yours
    std::fs::remove_file(&base).unwrap(); std::fs::rename(w.base.join("moved"), &base).unwrap();
    tw_flow::sys::symlink(&yours, &tmp).unwrap();
    tw_flow::store::tasks::update(&id, |t| { t.put("stage", "done"); Ok(tw_flow::store::tasks::Change::Write) }).unwrap();
    tw_flow::leftovers::sweep::sweep();
    assert!(server.try_wait().unwrap().is_none() && yours.join("index.html").exists());
    server.kill().unwrap(); let _ = server.wait();
}

#[test]
fn the_build_an_approved_plan_starts_waits_for_room_on_a_nearly_full_disk() {
    let w = world_with(Opts { repo: true, settings: json!({ "plan.approve": "you", "worker.agent": "omp" }), ..Default::default() });
    unsafe { std::env::set_var("TERN_WINGMAN_SANDBOX", "bwrap") };
    w.patch(|s| s["pids"] = json!(true));
    w.script(json!({ "worker": [{ "plan": "# Plan\n\n1. Add f.txt.\n", "note": "The plan is written." }, { "status": "working" }] }));
    let id = w.add("Planned");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "plan");
    unsafe { std::env::set_var("TERN_WINGMAN_FREE", "2000000000") };
    tw_flow::actions::plan::approve_plan(&id).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "queued", "{}", t.at("failure"));
    assert!(t.s("msg").starts_with("Disk nearly full on ") && t.at("plan").b("approvedAt") && !t.at("plan").b("built"), "{}", t.s("msg"));
    unsafe { std::env::set_var("TERN_WINGMAN_FREE", "1000000000000") };
    assert_eq!(tw_flow::actions::start::start_queued(&w.socket), vec![id.clone()]);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    assert!(t.at("plan").b("built") && !t.b("diskWait"));
}

#[test]
// A symlink: on Windows one needs Developer Mode or an admin account, so this is Unix-only here.
#[cfg(unix)]
fn a_link_reached_through_another_link_is_never_taken_away() {
    let w = world();
    let id = w.add("Linked twice");
    // your folder, with a link of yours in it; the task's folder named through a link to that folder
    let yours = w.base.join("home/stuff");
    std::fs::create_dir_all(yours.join("site")).unwrap();
    std::fs::write(yours.join("site/keep.txt"), "mine\n").unwrap();
    tw_flow::sys::symlink(&yours.join("site"), &yours.join("shortcut")).unwrap();
    let base = tw_flow::temp::board_base();
    std::fs::create_dir_all(&base).unwrap();
    tw_flow::sys::symlink(&yours, &base.join("parent")).unwrap();
    let tmp = base.join("parent/shortcut");
    tw_flow::store::tasks::update(&id, |t| { t.put("tmp", tmp.display().to_string()); t.put("stage", "done"); Ok(tw_flow::store::tasks::Change::Write) }).unwrap();
    assert_eq!(tw_flow::leftovers::free(&task(&id)), 0);
    tw_flow::leftovers::sweep::sweep();
    assert!(std::fs::symlink_metadata(yours.join("shortcut")).map(|m| m.file_type().is_symlink()).unwrap_or(false), "your link stays");
    assert!(yours.join("site/keep.txt").exists());
}
