//! More of several attempts at one task: a mark per attempt, a count above the free slots waits its turn while a reply and
//! a stop reach every attempt, and research-only attempts whose chosen report is the task's. Every attempt is omp.
use crate::common;
use common::*;
use serde_json::json;
use tw_flow::attempts::words::{attempts_shown, mark_of, marks_line, standing_of};
use tw_flow::json::*;

#[test]
fn a_mark_per_attempt_passed_at_work_out_with_why_waiting_for_a_slot_asking_you() {
    let at = tw_flow::clock::now();
    let c = |letter: &str, agent: &str, more: serde_json::Value| { let mut o = obj(json!({ "letter": letter, "agent": agent, "settings": { "worker.agent": agent } })); for (k, v) in more.as_object().cloned().unwrap_or_default() { o.insert(k, v); } o };
    let tries = vec![c("A", "omp", json!({ "stage": "tried" })), c("B", "omp", json!({ "stage": "working", "state": "working", "progress": 60 })), c("C", "omp", json!({ "stage": "failed", "failure": { "stage": "check" } }))];
    assert_eq!(marks_line(&tries, at), "A omp ✓ · B omp working 60% · C omp ✗ check");
    assert_eq!(mark_of(&c("D", "omp", json!({ "stage": "queued" })), at), "D omp waits for a slot");
    assert_eq!(mark_of(&c("E", "omp", json!({ "stage": "asks" })), at), "E omp ? asks you");
    assert_eq!(mark_of(&c("A", "omp", json!({ "stage": "checking" })), at), "A omp checking");
    assert_eq!(mark_of(&c("A", "omp", json!({ "stage": "nosummary" })), at), "A omp ✗ no summary");
    assert_eq!(["tried", "failed", "asks", "queued", "working", "stopped"].map(|stage| standing_of(&obj(json!({ "stage": stage })), at)), ["passed", "out", "needs", "waits", "works", "out"]);
    // an agent whose terminal is gone is out; one cut off by its provider that the board tries again is still in it
    assert_eq!(standing_of(&obj(json!({ "stage": "working", "last": { "gone": true } })), at), "out");
    assert_eq!(standing_of(&obj(json!({ "stage": "failed", "waiting": { "who": "agent", "until": at + 60000, "for": 1 }, "failure": { "at": 1 } })), at), "works");
    // the task's own bar is the attempts' average, and one that asks makes the task need you
    let shown = attempts_shown(&tries, at);
    assert_eq!((shown.state, shown.progress), ("working", Some(87)));
    let mut more = tries.clone(); more.push(c("D", "omp", json!({ "stage": "asks" })));
    assert_eq!(attempts_shown(&more, at).state, "blocked");
}

#[test]
fn a_count_above_the_free_slots_waits_a_reply_goes_to_every_attempt_stop_stops_them_all() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never", "board.agents": 2 }), ..Default::default() });
    let mut s1 = step(1); s1["status"] = json!("working");
    let mut s2 = step(2); s2["status"] = json!("working");
    w.script(json!({ "worker": [s1, s2] }));
    let id = w.add("Talk");
    delegate_with(&id, json!({ "attempts.by": 3 }));
    tw_flow::runner::drain_jobs(&|job, id, extra| { tw_flow::jobs::run_job(job, id, extra); });
    assert_eq!(kids(&id).iter().map(|c| c.t("stage")).collect::<Vec<_>>(), vec!["working", "working", "queued"]);
    assert_eq!(tw_flow::attempts::words::marks_line(&kids(&id), tw_flow::clock::now()), "A omp working · B omp working · C omp waits for a slot");
    assert_eq!(row(&id).s("state"), "working");
    assert_eq!(tw_flow::actions::talk::tell(&id, "Use tabs.", false).unwrap().msg, "Sent to 2 attempts (A, B)");
    let lasts = |w: &World| w.state().arr("panes").iter().filter(|p| p.at("agent").is_object()).map(|p| p.at("agent").arr("prompts").last().map(text).unwrap_or_default()).collect::<Vec<_>>();
    assert!(lasts(&w).iter().all(|p| p.contains("Use tabs.")), "{:?}", lasts(&w));
    use tw_flow::store::settings::lookup::Scope;
    assert!(tw_flow::store::settings::show::show_text(&Scope::task(&task(&id))).contains("Attempts: A omp · B omp · C omp"));
    let d = tw_flow::actions::finish_line::details(&id).unwrap();
    assert_eq!(d.arr("attempts").iter().map(|a| (a.t("letter"), a.t("agent"), a.t("standing"))).collect::<Vec<_>>(), vec![("A".into(), "omp".into(), "works".into()), ("B".into(), "omp".into(), "works".into()), ("C".into(), "omp".into(), "waits".into())]);
    assert!(tw_flow::actions::archive::archive(&id).unwrap_err().msg.contains("still active"));
    tw_flow::actions::talk::stop(&id).unwrap();
    assert_eq!(task(&id).s("stage"), "stopped");
    assert_eq!(kids(&id).iter().map(|c| c.t("stage")).collect::<Vec<_>>(), vec!["stopped", "stopped", "todo"]);
}

#[test]
fn research_only_several_reports_the_reviewer_reads_them_and_the_chosen_report_is_the_tasks() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "repos" }), ..Default::default() });
    w.script(json!({ "worker": [{ "note": "Report A written." }, { "note": "Report B written." }], "picker": [{ "comparison": { "pick": "A", "why": "A is better sourced." } }] }));
    let id = tw_flow::actions::filing::add(&w.root, "Look into it", tw_flow::actions::filing::AddOpts { research: Some(true), ..Default::default() }).unwrap().t("id");
    delegate_with(&id, json!({ "attempts.by": "omp, omp", "attempts.pick": "reviewer" }));
    assert!(kids(&id).iter().all(tw_flow::research::is_research), "an attempt is research only as its task is");
    let folder = |id: &str| tw_flow::research::report_folder(&obj(json!({ "id": id })));
    for (kid, body) in [("proj/1a", "# A\n"), ("proj/1b", "# B\n")] { std::fs::create_dir_all(folder(kid)).unwrap(); std::fs::write(folder(kid).join("report.md"), body).unwrap(); }
    let t = settle_all(&id);
    assert_eq!(t.at("picked").s("letter"), "A", "{} {} {}", t.s("stage"), t.at("comparison"), t.at("failure"));
    assert_eq!(t.at("comparison").at("wrote"), &json!(true));
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(read(&tw_flow::research::report_folder(&t).join(t.at("report").s("file"))), "# A\n", "the chosen attempt's report is the task's");
    assert_eq!(git(&w.root, &["branch", "--list", "tw/*"]), "", "nothing of it stays in the repo");
    // what it was told
    let mut asked = t.clone(); asked.put("comparing", json!({ "pick": "reviewer" }));
    let a = obj(json!({ "letter": "A", "agent": "omp", "id": "proj/1a", "summary": "Report A written." }));
    let b = obj(json!({ "letter": "B", "agent": "omp", "id": "proj/1b" }));
    let said = tw_flow::attempts::compare::compare_brief(&asked, &[a, b], true);
    assert!(said.contains("This task is research only: each attempt's whole result is a report"), "{said}");
    assert!(said.contains(&format!("its report: {}/", folder("proj/1a").display())), "{said}");
    assert!(regex::Regex::new(&format!(r"Then write one report from all of them.*Save it in {}/", regex::escape(&folder(&id).display().to_string()))).unwrap().is_match(&said), "{said}");
    assert!(said.contains("\"pick\": \"<the letter of the attempt to keep: A or B>\""), "{said}");
}
