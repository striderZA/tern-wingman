//! The selected task as Tern's card: what it is and where it stands, what it needs from you, the facts, its description, its
//! reviews, what its agent said and, on the whole page, every setting it runs with. Beside the list it is a card of 44 to
//! 56 characters; the whole page (`alt+t`) is the same parts, wider. Every button is a key of the board's (acts.rs).
use super::acts::{acts, Act};
use super::{button, muted, tone};
use crate::board::keys::key_name;
use crate::board::state::State;
use crate::board::tags::number_tag;
use crate::board::update::edit::value_say;
use crate::json::*;
use crate::shown::review_words::{review_note, round_words};
use crate::shown::states::{failed_review, failure_for, reviewer_word, standing, under_review};
use crate::shown::words::{age, clean, left, pr_number};
use crate::status_words::{needs, review_tally};
use tern_sdk::ui::{self, Bound, Extent, Node, Tone};

fn ucfirst(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
fn act_button(a: &Act, primary_only: bool) -> ui::Button<()> {
    let _ = primary_only;
    button(&a.label, &format!("k:{}", crate::board::keys::entry(a.k).name), a.variant, &a.key())
}
/// What the task needs from you, as a card of its own in the state's tone: its headline and the words under it.
fn alert(s: &State, r: &Obj) -> Option<Node<()>> {
    let card = |tone: Tone, head: &str, body: String| -> Node<()> {
        let mut c = ui::card().key("alert").tone(tone).head(head.to_string());
        if !body.trim().is_empty() { c = c.child(ui::text(body).key("body")); }
        c.into()
    };
    if r.b("archivedAt") { return Some(card(Tone::Muted, "Archived", format!("Read-only. {} restores it. Its agent ended and its temporary files went; its worktree, branch and history are kept.", key_name("archive")))); }
    let note = review_note(r);
    if let Some(f) = failure_for(r) {
        let head = if r.s("kind") == "auth" { ucfirst(needs("auth").unwrap_or("needs a login")) } else { "Went wrong".to_string() };
        let next = if f.b("sentAt") { "Sent to the agent. Kept here until it works.".to_string() } else if f.b("agentCanFix") { format!("The agent can fix this: {} sends it.", key_name("sendBack")) } else { "This needs you first.".into() };
        let title = if f.s("title").eq_ignore_ascii_case(&head) { String::new() } else { format!("{}\n", f.s("title")) };
        let detail = if f.b("detail") { format!("\n{}", f.s("detail")) } else { String::new() };
        return Some(card(Tone::Error, &head, format!("{title}{next}{detail}")));
    }
    if r.s("state") == "blocked" && r.s("stage") == "approval" && r.b("syncBlocked") {
        return Some(card(Tone::Warning, "Behind main", format!("Cannot be approved yet: {}. The board keeps trying to bring it up to date.", r.at("syncBlocked").s("why"))));
    }
    if failed_review(r) {
        let tally = review_tally(r);
        return Some(card(Tone::Error, "Review failed", format!("{}{} sends the review to the agent to fix. {} merges it anyway, and asks first.", if tally.is_empty() { String::new() } else { format!("It found {tally}. ") }, key_name("sendBack"), key_name("yes"))));
    }
    if r.s("state") == "blocked" && r.s("stage") != "approval" {
        let head = needs(r.s("kind")).map(ucfirst).unwrap_or_else(|| "Needs you".into());
        let said = if !note.is_empty() { note } else { r.t("said") };
        return Some(card(Tone::Error, &head, if said.eq_ignore_ascii_case(&head) { String::new() } else { said }));
    }
    if r.s("state") == "error" {
        let said = [note, r.t("said")].into_iter().find(|x| !x.is_empty()).unwrap_or_else(|| "It failed".into());
        return Some(card(Tone::Error, if r.s("stage") == "nosummary" { "Stopped without a summary" } else { "Went wrong" }, said));
    }
    let _ = s;
    None
}
fn change(r: &Obj) -> Option<ui::Span> {
    let st = crate::re!(r"(\d+) files? changed(?:, (\d+) insertions?\(\+\))?(?:, (\d+) deletions?\(-\))?");
    let size = match st.captures(r.s("stat")) { Some(m) => format!("{} file{}, +{} −{}", &m[1], if &m[1] == "1" { "" } else { "s" }, m.get(2).map(|x| x.as_str()).unwrap_or("0"), m.get(3).map(|x| x.as_str()).unwrap_or("0")), None => clean(r.s("stat")) };
    let pr = if r.b("pr") { pr_number(r) } else { String::new() };
    let said = [pr, size].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    (!said.is_empty()).then(|| ui::span(said))
}
/// The facts, a label and its value each.
fn facts(s: &State, r: &Obj, full: bool) -> ui::Kv<()> {
    let snap = r.at("snap");
    let ink = tone::mark(r);
    let stand = if r.b("archivedAt") { "archived".to_string() } else if under_review(r) { reviewer_word(r).to_string() } else { standing(r) };
    let rw = round_words(r);
    let working = r.s("state") == "working";
    let when = if r.b("at") { format!("{}{}{}", if working { "for " } else { "" }, age(s.now - r.i("at")), if working { "" } else { " ago" }) } else { String::new() };
    let mut kv = ui::kv().key("kv");
    kv = kv.item("State", ui::span(format!("{ink} {stand}{}{}", if rw.is_empty() { String::new() } else { format!(" · {rw}") }, if when.is_empty() { String::new() } else { format!(" · {when}") })));
    if r.at("progress").is_number() && r.s("state") != "done" {
        kv = kv.item("Progress", ui::span(format!("{}%{}", r.i("progress"), if r.at("eta").is_number() { format!(" · {} left", left(r.i("eta"))) } else { String::new() })));
    }
    let note = review_note(r);
    if working && !note.is_empty() && !note.eq_ignore_ascii_case(&stand) { kv = kv.item("Now", ui::span(note)); }
    if r.b("app") && !under_review(r) && r.s("app") != crate::store::files::me() { kv = kv.item("On it", ui::span(clean(r.s("app")))); }
    let made = crate::automations::told::made_by_words(r);
    if !made.is_empty() { kv = kv.item("Made by", ui::span(made)); }
    if let Some(c) = change(r) { kv = kv.item("Change", c); }
    for (label, key) in [("Branch", "branch"), ("Worktree", "tree")] {
        let v = snap.t(key);
        if !v.is_empty() && (full || key == "branch") { kv = kv.item(label, ui::span(v).style("mono")); }
    }
    if full { kv = kv.item("Task", ui::span(r.t("id")).style("mono")); }
    kv
}
/// How each review went, oldest first, and the latest in words.
fn reviews(r: &Obj, full: bool) -> Vec<Node<()>> {
    let hist = crate::store::reviews::review_history(r);
    if hist.is_empty() { return vec![]; }
    let line = |e: &Value| -> String {
        if e.b("error") { return "– No verdict".into(); }
        if crate::gate::is_tagged(e) { let t = crate::gate::tally(e); return format!("{} {}{}", if crate::gate::passes(e) { "✓" } else { "✗" }, crate::gate::word(e), if t.is_empty() { String::new() } else { format!(" · {t}") }); }
        format!("{}/5", e.t("score"))
    };
    let mut out: Vec<Node<()>> = vec![ui::text(tern_sdk::spans![ui::span(format!("Reviews · {}", hist.len())).style("strong")]).key("reviews-head").into()];
    let mut kv = ui::kv().key("reviews");
    let shown: Vec<&Value> = if full { hist.iter().rev().collect() } else { hist.iter().rev().take(1).collect() };
    for e in shown {
        kv = kv.item(format!("Review {}", e.i("round")), ui::span(line(e)));
        if full && e.b("summary") { kv = kv.item("", ui::span(e.t("summary")).style("muted")); }
    }
    if hist.len() > 1 { kv = kv.item("History", ui::span(hist.iter().map(|e| if e.b("error") { "no verdict" } else if crate::gate::is_tagged(e) { if crate::gate::passes(e) { "pass" } else { "fail" } } else { "scored" }).collect::<Vec<_>>().join(" → "))); }
    out.push(kv.into());
    out
}
fn settings(r: &Obj) -> Option<Node<()>> {
    let rows: Vec<&Value> = r.at("snap").arr("settings").iter().filter(|x| x.s("kind") == "work").collect();
    if rows.is_empty() { return None; }
    let mut kv = ui::kv().key("settings");
    for x in rows { kv = kv.item(format!("{}{}", x.s("name"), if x.b("own") { " *" } else { "" }), ui::span(value_say(x.at("value"))).style("mono")); }
    Some(ui::col().key("settings-part").gap("xs").child(ui::text(tern_sdk::spans![ui::span("Settings").style("strong")]).key("settings-head")).child(kv).into())
}
/// The card (beside the list) or the whole page's body (`full`).
pub fn card(s: &State, r: &Obj, full: bool) -> Node<()> {
    let tag = number_tag(r, &s.data.keys);
    let title = format!("{}{}", if tag.is_empty() { String::new() } else { format!("{tag}  ") }, if r.b("title") { clean(r.s("title")) } else { "(no title)".into() });
    let tn = tone::of(r);
    let all = acts(s, r);
    let mut c = ui::card().key("detail").tone(tn).head(title).meta(if r.b("archivedAt") { "archived".to_string() } else { standing(r) });
    if let Some(a) = all.first().filter(|a| a.variant == "primary") { c = c.end(act_button(a, true)); }
    if let Some(a) = alert(s, r) { c = c.child(a); }
    // The buttons come first: below a long description or the settings of the whole page they would be out of reach.
    let mut bar = ui::row().key("bar").gap("sm").wrap(true);
    for a in all.iter().skip(usize::from(all.first().is_some_and(|a| a.variant == "primary"))) { bar = bar.child(act_button(a, false)); }
    if !full { bar = bar.child(button("Whole task", "k:panel", "quiet", "alt+t")); }
    c = c.child(bar);
    c = c.child(facts(s, r, full));
    let said = r.t("said");
    let desc = clean(r.s("description"));
    if !desc.trim().is_empty() { let d = if full || desc.chars().count() <= 400 { desc } else { format!("{}…", desc.chars().take(400).collect::<String>()) }; c = c.child(ui::md(d).key("description")); }
    for n in reviews(r, full) { c = c.child(n); }
    if !said.trim().is_empty() && crate::board::update::actions::has_agent(r) { c = c.child(ui::col().key("said").gap("xs").child(ui::text(tern_sdk::spans![ui::span(if under_review(r) { "The reviewer says" } else { "The agent said" }).style("strong")]).key("said-head")).child(ui::md(said).key("said-md"))); }
    if full { if let Some(n) = settings(r) { c = c.child(n); } }
    let c = if full { c.max(Bound::w(Extent::Ch(110.0))) } else { c.min(Bound::w(Extent::Ch(44.0))).max(Bound::w(Extent::Ch(56.0))) };
    c.into()
}
/// A heading's card: what the row is, for the one that has no task.
pub fn heading_card(s: &State) -> Option<Node<()>> {
    let h = crate::board::update::heads::selected(s)?;
    let crate::board::state::Row::Head { name, machine, .. } = h else { return None };
    let title = if *machine { crate::board::update::heads::label(s) } else { crate::shown::words::repo_label(name) };
    let mut c = ui::card().key("detail").head(title).meta("heading").child(ui::text(muted(format!("{} folds and unfolds it. {} puts you in its settings.", key_name("enter"), key_name("settings")))).key("body"));
    // A heading with a coordinator (the machine's top row, a repo's heading): how it stands and what it last said.
    if let Some(to) = crate::board::update::heads::coordinator_of(s) { c = c.child(coordinator(s, &to)); }
    Some(c.into())
}
/// A coordinator as a card part: its state, its program, what it asks you or last said, and the keys that talk to it.
fn coordinator(s: &State, to: &str) -> Node<()> {
    let line = s.data.coords.iter().find(|c| c.to == to).cloned().unwrap_or_else(|| crate::board::data::CoLine { to: to.into(), name: if to.is_empty() { crate::status_words::COORDINATOR.into() } else { format!("{} coordinator", to.strip_prefix("project:").unwrap_or(to)) }, state: "none".into(), ..Default::default() });
    let mut kv = ui::kv().key("coordinator").item("Coordinator", ui::span(line.name.clone()));
    kv = kv.item("State", ui::span(crate::status_words::coordinator_stands(&line.state, &line.error)));
    if !line.kind.is_empty() { kv = kv.item("Program", ui::span(line.kind.clone())); }
    if line.queue > 0 { kv = kv.item("Waiting", ui::span(format!("{} message{} not typed in yet", line.queue, if line.queue == 1 { "" } else { "s" }))); }
    if !line.error.is_empty() { kv = kv.item("Error", ui::span(line.error.clone()).style("error")); }
    let said = if !line.asks.is_empty() { line.asks.clone() } else { line.said.clone() };
    let mut col = ui::col().key("coordinator-part").gap("xs").child(kv);
    if !said.trim().is_empty() { col = col.child(ui::md(said).key("coordinator-said")); }
    col = col.child(ui::text(muted(format!("{} talks to it, {} goes into it, {} hides its message.", key_name("talk"), key_name("open"), key_name("chatMessage")))).key("coordinator-keys"));
    col.into()
}
