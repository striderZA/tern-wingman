//! An older version of an agent program: the board's own arguments it does not take yet are left out (Codex before
//! 0.156.0 quit at once on `--no-daemon`, and every review "timed out waiting for agent startup": HP-11, issue #138),
//! and a program that quits as it starts says why.
use crate::common;
use common::*;
use tw_flow::json::{json, Value};
use tw_flow::agents::start::{start_args, StartOpts};
use tw_flow::json::*;

fn work() -> Value { json!({ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }) }
fn pass() -> Value { json!({ "verdict": { "meets": true, "findings": [], "text": "Looks right." } }) }
fn codex_at(v: &str) {
    let f = tw_flow::store::files::data_dir().join("versions.json");
    let mut all = tw_flow::store::files::read_json(&f).unwrap_or(json!({}));
    all["codex"] = json!({ "v": v, "at": tw_flow::clock::now(), "found": true });
    tw_flow::store::files::write_json(&f, &all).unwrap();
}
fn codex_args() -> Vec<String> { start_args("codex", &StartOpts::default()).unwrap() }
fn codex_starts(w: &World) -> Vec<String> { calls(w).into_iter().filter(|c| c.starts_with("agent start") && c.contains("--kind codex")).collect() }

#[test]
fn codex_is_given_no_daemon_only_from_the_version_that_has_it() {
    let _w = world();
    for (v, has) in [("0.153.4", false), ("0.155.1", false), ("0.156.0", true), ("0.162.1", true), ("", true)] {
        codex_at(v);
        assert_eq!(codex_args().contains(&"--no-daemon".to_string()), has, "codex {v:?}: {:?}", codex_args());
        assert_eq!(codex_args()[0], "--dangerously-bypass-approvals-and-sandbox");
    }
}


