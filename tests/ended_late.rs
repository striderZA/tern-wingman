//! A turn that stopped without a summary says the agent's words, never the program's input box and the lines drawn
//! under it (#406); and a screen with no input box is kept whole. The screen is the pane's, as Tern reads it.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::json::*;

const SCREEN: &str = "I looked at the failing test and stopped: the fixture is missing.\n\n────────────────────────────────────────\n❯ \n────────────────────────────────────────\n  ~/repo · main · omp\n";

#[test]
fn a_turn_that_stopped_without_a_summary_says_the_agents_words_not_its_status_lines() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    w.script(json!({ "worker": [{ "files": { "x.txt": "x\n" }, "note": null, "screen": SCREEN }] }));
    let id = w.add("No summary");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "nosummary");
    assert_eq!(t.s("msg"), "I looked at the failing test and stopped: the fixture is missing.");
    for junk in ["~/repo", "omp", "❯", "────"] { assert!(!t.s("screen").contains(junk), "{}", t.s("screen")); }
}

#[test]
fn a_screen_with_no_input_box_is_kept_whole() {
    let words = tw_flow::agents::screen_text::agent_words;
    assert_eq!(words("I ran out of context\n> "), tw_flow::agents::screen_text::screen_text("I ran out of context\n> "));
    // a rule the agent wrote itself, far from the end, is not taken for a box
    let ruled = format!("Part one\n{}\nPart two\n{}\nline\nline\nline\nline\nline\nline\nline\nline\nline", "─".repeat(20), "─".repeat(20));
    assert!(words(&ruled).contains("Part two"), "{}", words(&ruled));
    // two rules the agent wrote itself near the end hold no prompt: kept
    let parts = format!("Intro\n{}\nDetails\n{}\nConclusion", "─".repeat(20), "─".repeat(20));
    assert!(words(&parts).contains("Conclusion"), "{}", words(&parts));
    // a prompt with no rules round it
    assert_eq!(words("Stopped\n❯ \n  mode line\n"), "Stopped");
    // an input box with edges, and a line typed into it
    assert_eq!(words("Done here.\n╭──────────────╮\n│ > half typed │\n╰──────────────╯\n  ? for shortcuts"), "Done here.");
}
