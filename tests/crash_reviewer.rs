//! Reviewer exits stay on the existing verdict-guarded path (WNG-64 P3): a reviewer that wrote its verdict is not
//! re-run when its program exits, and one that exited before a verdict is re-run once, then fails with that message.
use crate::common::*;
use serde_json::{json, Value};
use tw_flow::json::*;

fn reviewer_starts(w: &World) -> usize { calls(w).iter().filter(|c| regex::Regex::new(r"^agent start \S+-r ").unwrap().is_match(c)).count() }

#[test]
fn a_reviewer_that_exits_after_its_verdict_is_not_rerun_and_one_that_exits_before_is_rerun_once() {
    let work = json!({ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." });
    let reviewer_world = |reviewer: Value| {
        let w = world_with(Opts { repo: true, settings: json!({ "worker.crashRecovery": true }), ..Default::default() });
        w.script(json!({ "worker": [work.clone()], "reviewer": reviewer }));
        w
    };
    // It wrote its verdict, then its program exited: the verdict is read, the review is not run again.
    {
        let w = reviewer_world(json!([{ "verdict": { "meets": true, "findings": [], "text": "Looks right." }, "exit": true }]));
        let id = w.add("Verdict then exit");
        delegate(&id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
        assert_eq!(reviewer_starts(&w), 1);
    }
    // Killed before a verdict, twice: one more review by itself, then the existing failure.
    {
        let dies = json!({ "status": "working", "then": { "exit": true }, "after": 2 });
        let w = reviewer_world(json!([dies.clone(), dies]));
        let id = w.add("Exit before verdict");
        delegate(&id);
        let t = settle(&id);
        assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
        assert_eq!(reviewer_starts(&w), 2, "one more review, then failed");
        assert!(t.at("failure").s("detail").contains("the reviewer exited without a verdict"), "{}", t.at("failure"));
    }
}
