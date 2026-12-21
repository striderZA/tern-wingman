//! Who said what in a task's chat, as in the Coordinator's: your words and the agent's with no label, and
//! what others sent it under their own name: the board's brief and its own prompts ("Board:"), the Coordinator's
//! ("Coordinator:"). The same in the box and for another machine's task.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::json::*;
use tw_flow::store::said_by::{note_board, note_person, senders};



fn of(id: &str, sent: &[(&str, i64)]) -> Vec<String> { senders(id).of(sent) }

#[test]
fn what_nobody_noted_is_yours_and_your_words_stay_yours_on_their_way_in() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let id = w.add("Make f");
    tw_flow::clock::set(Some(1_000_000));
    // typed into the program's own box: nobody noted it; the board's brief, sent before the board kept who sent what
    assert_eq!(of(&id, &[("look at the logs", 1_000_000), (&format!("Work board task {id}, role: agent.\n\nMake f"), 0)]), vec!["you", "board"]);
    // your words, then the board typing them in: still yours, also where two went in as one
    note_person(&id, "you", "yes"); note_board(&id, "yes");
    note_person(&id, "you", "and  then\nthat"); note_person(&id, "you", "one more"); note_board(&id, "and then that\n\none more");
    assert_eq!(of(&id, &[("yes", 1_000_500), ("and then that\n\none more", 1_000_500)]), vec!["you", "you"]);
    // the board's own words, even where they start as yours did
    tw_flow::clock::advance(60_000); note_board(&id, "yes, and the check failed");
    assert_eq!(of(&id, &[("yes", 1_000_500), ("yes, and the check failed", 1_060_100)]), vec!["you", "board"]);
    // your words inside the board's own (a plan sent back with them): yours
    let words = tw_flow::plan::back_words(&task(&id), "Please include a rollback step");
    note_person(&id, "you", "Please include a rollback step"); tw_flow::store::said_by::carry(&id, "Please include a rollback step", &id, &words); note_board(&id, &words);
    assert_eq!(of(&id, &[(&words, 1_060_200)]), vec!["you"]);
}

#[test]
fn the_same_words_twice_are_each_their_own_senders_in_the_order_they_were_said() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let (a, b) = (w.add("Make a"), w.add("Make b"));
    tw_flow::clock::set(Some(2_000_000));
    // the Coordinator says "continue", then you do
    for id in [&a, &b] { note_person(id, "coordinator", "continue"); note_board(id, "continue"); }
    tw_flow::clock::advance(120_000);
    note_person(&a, "you", "continue"); note_board(&a, "continue");
    assert_eq!(of(&a, &[("continue", 2_000_400), ("continue", 2_120_300)]), vec!["coordinator", "you"]);
    // only the newer one still in what is read: it is yours
    assert_eq!(of(&a, &[("continue", 2_120_300)]), vec!["you"]);
    // the second typed into the agent's own box: nobody noted it, so it is yours, and the first stays the Coordinator's
    assert_eq!(of(&b, &[("continue", 2_000_400), ("continue", 2_120_300)]), vec!["coordinator", "you"]);
    // a program that says no time: in order
    assert_eq!(of(&a, &[("continue", 0), ("continue", 0)]), vec!["coordinator", "you"]);
    // long after the Coordinator's, the same words typed into the agent's own box: yours, also once the Coordinator's
    // has left what is read
    let c = w.add("Make c");
    tw_flow::clock::set(Some(3_000_000)); note_person(&c, "coordinator", "continue"); note_board(&c, "continue");
    assert_eq!(of(&c, &[("continue", 3_000_100), ("continue", 3_600_000)]), vec!["coordinator", "you"]);
    assert_eq!(of(&c, &[("continue", 3_600_000)]), vec!["you"]);
    // you, then the Coordinator a moment later: in that order, however close the times the conversation has
    let d = w.add("Make d");
    tw_flow::clock::set(Some(3_999_000)); note_person(&d, "you", "continue"); note_board(&d, "continue");
    tw_flow::clock::set(Some(4_000_000)); note_person(&d, "coordinator", "continue"); note_board(&d, "continue");
    for at in [(3_999_500, 4_000_500), (4_000_800, 4_000_900), (0, 0)] { assert_eq!(of(&d, &[("continue", at.0), ("continue", at.1)]), vec!["you", "coordinator"], "{at:?}"); }
    tw_flow::clock::set(Some(2_120_400));
    // two texts alike in their first 200 characters are still two
    let long = "x".repeat(250);
    let (one, two) = (format!("{long} one"), format!("{long} two"));
    note_board(&a, &one); note_person(&a, "you", &two); note_board(&a, &two);
    assert_eq!(of(&a, &[(&one, 2_120_500), (&two, 2_120_500)]), vec!["board", "you"]);
}
