//! The four kinds restored from herdr-wingman (claude, codex, pi, opencode): their rows in the one table, the settings that
//! name them (a valid configuration, with each one's models, efforts and access checked as herdr-wingman checks them), and
//! the refusal of a start the board cannot make yet (adapter::ready), which never falls back to omp. The lists and levels
//! the programs give are fixtures here: no test runs a real program.
use crate::common;
use common::*;
use serde_json::json;
use tw_core::tern::ops;
use tw_flow::agents::access::{too_old, why_not as access_why_not};
use tw_flow::agents::adapter;
use tw_flow::agents::efforts::{self, Ask};
use tw_flow::agents::kinds::{all, kind, program, EffortsRead, Read};
use tw_flow::agents::models::listed::{kept_names, listed, read, Listing};
use tw_flow::agents::models::server;
use tw_flow::agents::start::{flag_args, start_args, StartOpts};
use tw_flow::json::*;
use tw_flow::store::settings::change::set_value;
use tw_flow::store::settings::lookup::{setting_text, Scope};

fn has(text: &str, re: &str) -> bool { regex::Regex::new(re).unwrap().is_match(text) }
fn refused(name: &str, value: &str, re: &str) { let e = set_value(name, &json!(value), &Scope::you()).unwrap_err(); assert!(has(&e.msg, re), "{name} {value}: {re}: {}", e.msg); }
fn taken(name: &str, value: &str) { set_value(name, &json!(value), &Scope::you()).unwrap_or_else(|e| panic!("{name} {value}: {}", e.msg)); assert_eq!(setting_text(name, None), value); }
fn args(k: &str, o: StartOpts) -> Vec<String> { flag_args(k, &o).unwrap_or_else(|e| panic!("{k}: {}", e.msg)) }
fn with_access(access: &str) -> StartOpts { StartOpts { access: access.into(), ..Default::default() } }
fn refused_start(k: &str, access: &str) -> String { flag_args(k, &with_access(access)).unwrap_err().msg }
/// The lists the programs gave, as the board keeps them.
fn lists(v: serde_json::Value) {
    let now = tw_flow::clock::now();
    let mut o = serde_json::Map::new();
    // "fmt": 2 is the list readers' current format (listed.rs FORMAT): an entry without it is not kept.
    for (k, l) in v.as_object().unwrap() { o.insert(k.clone(), json!({ "fmt": 2, "at": now, "taken": l["taken"], "shown": l["shown"] })); }
    std::fs::write(tw_flow::store::files::data_dir().join("models.json"), serde_json::Value::Object(o).to_string()).unwrap();
}
/// The levels the programs said, as the board keeps them.
fn said(v: serde_json::Value) {
    let now = tw_flow::clock::now();
    let mut o = serde_json::Map::new();
    for (k, l) in v.as_object().unwrap() { o.insert(k.clone(), json!({ "at": now, "levels": l["levels"], "by": l["by"] })); }
    std::fs::write(tw_flow::store::files::data_dir().join("efforts.json"), serde_json::Value::Object(o).to_string()).unwrap();
}
fn version(k: &str, v: &str) {
    let f = tw_flow::store::files::data_dir().join("versions.json");
    let mut all = tw_flow::store::files::read_json(&f).unwrap_or(json!({}));
    all[k] = json!({ "v": v, "at": tw_flow::clock::now(), "found": true });
    tw_flow::store::files::write_json(&f, &all).unwrap();
}
fn lv(e: &[&str]) -> serde_json::Value { json!(e.iter().map(|x| json!({ "effort": x, "description": "…" })).collect::<Vec<_>>()) }
fn codex_catalog() -> String {
    let all = ["low", "medium", "high", "xhigh", "max", "ultra"];
    json!({ "models": [
        { "slug": "gpt-6.1-sol", "visibility": "list", "supported_reasoning_levels": lv(&all) },
        { "slug": "gpt-6-luna", "visibility": "list", "supported_reasoning_levels": lv(&all[..5]) },
        { "slug": "codex-auto-review", "visibility": "hide", "supported_reasoning_levels": lv(&all[..5]) },
    ] }).to_string()
}
const CODEX: &str = r#"{"models":[{"slug":"gpt-6.1-sol","visibility":"list"},{"slug":"gpt-6-luna","visibility":"list"},{"slug":"codex-auto-review","visibility":"hide"}]}"#;
const PI: &str = "provider   model                      context  max-out  thinking  images\nanthropic  claude-opus-5-5            1M       128K     yes       yes\nfireworks  accounts/fw/models/glm-5p2  1.0M     16.4K    yes       no\n";
const CODEX_LEVELS: &[&str] = &["low", "medium", "high", "xhigh", "max", "ultra"];
const LUNA: &[&str] = &["low", "medium", "high", "xhigh", "max"];

#[test]
fn the_four_kinds_are_in_the_one_table_after_omp_and_their_names_and_programs_are_as_they_were() {
    let _w = world();
    let names: Vec<&str> = all().map(|k| k.name).collect();
    assert_eq!(names, ["omp", "claude", "codex", "pi", "opencode"]);
    for n in ["claude", "codex", "pi", "opencode"] { assert!(kind(n).is_some_and(|k| !k.checked.is_empty()), "{n} says what was checked"); }
    assert_eq!(program("claude"), "claude");
    assert_eq!(program("opencode"), "opencode");
}

#[test]
fn each_kind_starts_on_its_own_flags_for_its_model_effort_access_and_conversation() {
    let w = world();
    assert_eq!(args("claude", StartOpts { model: "opus".into(), effort: "high".into(), ..Default::default() }), ["--dangerously-skip-permissions", "--model", "opus", "--effort", "high"]);
    assert_eq!(args("claude", StartOpts { resume: "s-1".into(), ..Default::default() }), ["--resume", "s-1", "--dangerously-skip-permissions"]);
    assert_eq!(args("claude", StartOpts { session: "u-1".into(), ..Default::default() }), ["--session-id", "u-1", "--dangerously-skip-permissions"]);
    assert_eq!(args("codex", StartOpts { model: "gpt-6.1-sol".into(), effort: "high".into(), ..Default::default() }), ["--dangerously-bypass-approvals-and-sandbox", "--no-daemon", "-m", "gpt-6.1-sol", "-c", "model_reasoning_effort=\"high\""]);
    assert_eq!(args("codex", StartOpts { resume: "s-1".into(), ..Default::default() }), ["resume", "s-1", "--dangerously-bypass-approvals-and-sandbox", "--no-daemon"], "codex reopens by a subcommand");
    assert_eq!(args("pi", StartOpts { model: "anthropic/claude-opus-5-5".into(), effort: "high".into(), ..Default::default() }), ["--model", "anthropic/claude-opus-5-5", "--thinking", "high"]);
    assert_eq!(args("pi", StartOpts { resume: "p-1".into(), ..Default::default() }), ["--session-id", "p-1"]);
    assert_eq!(args("opencode", StartOpts { model: "anthropic/claude-opus-5-5".into(), ..Default::default() }), ["--auto", "-m", "anthropic/claude-opus-5-5"]);
    assert_eq!(args("opencode", StartOpts { resume: "o-1".into(), ..Default::default() }), ["--session", "o-1", "--auto"]);
    // A conversation the board names itself: Claude Code and pi take one; OpenCode and Codex name their own.
    assert_eq!(adapter::new_session("claude").map(|s| s.len()), Some(36));
    assert_eq!(adapter::new_session("pi").map(|s| s.len()), Some(36));
    assert_eq!(adapter::new_session("opencode"), None);
    assert_eq!(adapter::new_session("codex"), None);
    // Standing rules as a file for Claude Code; pi's rules ride as an argument of their own, and Codex's are a -c setting.
    let dir = w.base.clone();
    assert_eq!(adapter::standing("claude", "rules", &dir).unwrap()[0], "--append-system-prompt-file");
    assert_eq!(adapter::standing("pi", "rules", &dir).unwrap()[0], "--append-system-prompt");
    assert!(adapter::standing("opencode", "rules", &dir).unwrap().is_empty(), "OpenCode takes its rules in the first prompt");
}

#[test]
fn a_setting_that_names_one_of_the_four_is_valid_and_the_default_is_still_omp() {
    let _w = world();
    // The built-in defaults, from the settings list: not the test world's own overrides.
    for name in ["worker.agent", "reviewer.agent", "coordinator.agent"] {
        assert_eq!(tw_flow::store::settings_list::entry_of(name).unwrap().builtin, json!("omp"), "{name}");
    }
    for k in ["claude", "codex", "pi", "opencode"] { taken("worker.agent", k); }
    refused("worker.agent", "gemni", r#"no agent program "gemni"\. It must be omp, claude, codex, pi, opencode\."#);
}

#[test]
fn a_kind_the_board_cannot_start_yet_is_refused_at_the_start_and_never_started_as_omp() {
    let _w = world();
    let host = plugin::host(|_, _| Ok(json!({})));
    for k in ["claude", "codex", "pi"] {
        let e = ops::answer(&host.link, "agent.start", &json!({ "name": "tw-a-1", "kind": k, "pane_id": "1", "args": [] })).unwrap_err();
        assert_eq!(e.code, "adapter_not_ready", "{k}");
        assert!(e.message.starts_with(&format!("Set the role to omp: the board cannot start {k} yet")), "{}", e.message);
    }
    assert!(host.asked.lock().unwrap().is_empty(), "no tab was opened for any of them");
    // The same request for omp gets past the gate (it then fails on the pane it names, which is not there).
    let e = ops::answer(&host.link, "agent.start", &json!({ "name": "tw-a-1", "kind": "omp", "pane_id": "1", "args": [] })).unwrap_err();
    assert_ne!(e.code, "adapter_not_ready");
}

#[test]
fn start_args_refuses_a_kind_the_board_cannot_start_before_anything_is_opened() {
    let _w = world();
    for k in ["claude", "codex", "pi"] {
        let e = start_args(k, &StartOpts::default()).unwrap_err().msg;
        assert!(e.starts_with(&format!("Set the role to omp: the board cannot start {k} yet")), "{e}");
    }
    assert!(start_args("omp", &StartOpts::default()).is_ok(), "omp still starts");
    assert!(start_args("opencode", &StartOpts::default()).is_ok(), "opencode starts: its turn end is the Tern fallback");
}

#[test]
fn a_task_on_a_kind_the_board_cannot_start_fails_with_the_reason_and_no_agent_is_started() {
    let w = world();
    let id = w.add("On claude");
    tw_flow::store::tasks::patch(&id, |t| { t.put("settings", json!({ "worker.agent": "claude" })); }).unwrap();
    delegate(&id);
    let t = settle(&id);
    assert!(t.at("failure").to_string().contains("Set the role to omp: the board cannot start claude yet"), "{}", t.at("failure"));
    assert!(calls(&w).iter().all(|c| !c.starts_with("agent start")), "{:?}", calls(&w));
    assert!(calls(&w).iter().all(|c| !c.starts_with("workspace.create")), "no workspace is made before the refusal: {:?}", calls(&w));
}

#[test]
fn each_program_s_own_list_is_read_in_its_own_format() {
    let c = read(Read::Catalog, CODEX);
    assert_eq!(c.taken, ["gpt-6.1-sol", "gpt-6-luna", "codex-auto-review"]);
    assert_eq!(c.shown, ["gpt-6.1-sol", "gpt-6-luna"], "a hidden one is taken, not shown");
    let p = read(Read::Table, PI);
    assert_eq!(p.taken, ["anthropic/claude-opus-5-5", "claude-opus-5-5", "fireworks/accounts/fw/models/glm-5p2"]);
    assert_eq!(p.shown, ["anthropic/claude-opus-5-5", "fireworks/accounts/fw/models/glm-5p2"]);
}

#[test]
fn a_stale_pi_list_from_an_older_reader_is_not_served() {
    let _w = world();
    // What the buggy build wrote for a signed-out pi: no format field, and the sentence's words as models.
    let now = tw_flow::clock::now();
    let stale = json!({ "pi": { "at": now, "taken": ["No/models", "models"], "shown": ["No/models"] } });
    std::fs::write(tw_flow::store::files::data_dir().join("models.json"), stale.to_string()).unwrap();
    assert!(kept_names("pi").is_none(), "an entry from an older reader is not kept");
    taken("worker.agent", "pi/anthropic/claude-opus-5-5");
    let e = set_value("worker.agent", &json!("pi/No/models"), &Scope::you());
    assert!(e.is_ok(), "with no kept list the name is taken unchecked, not on the stale list's say-so");
}

#[test]
fn pi_signed_out_says_no_models_and_lists_none_so_no_fabricated_name_is_taken() {
    // The real text `pi --list-models` prints with exit 0 when no provider is signed in (pi 1.5.2).
    let signed_out = "No models available. Use /login to log into a provider via OAuth or API key. See:\n  docs/providers.md\n  docs/models.md\n";
    let p = read(Read::Table, signed_out);
    assert!(p.taken.is_empty() && p.shown.is_empty(), "the words of that sentence are not a provider and a model: {:?}", p.taken);
}

#[test]
fn a_pi_model_is_accepted_when_no_list_is_kept() {
    let _w = world();
    // Covers only: with no kept list for pi, a real name is accepted. It does not reach listed()'s empty-list branch
    // (TERN_WINGMAN_NO_MODEL_LIST returns the kept list first); that branch is untested.
    taken("worker.agent", "pi/anthropic/claude-opus-5-5");
    assert!(!matches!(listed("pi", false), Listing::Names(_)), "no list of names is kept for a signed-out pi");
}

#[test]
fn a_codex_or_pi_model_the_program_does_not_take_is_refused_with_the_ones_it_does() {
    let _w = world();
    lists(json!({
        "codex": { "taken": ["gpt-6.1-sol", "gpt-6-luna", "codex-auto-review"], "shown": ["gpt-6.1-sol", "gpt-6-luna"] },
        "pi": { "taken": ["anthropic/claude-opus-5-5", "claude-opus-5-5", "fireworks/accounts/fw/models/glm-5p2"], "shown": ["anthropic/claude-opus-5-5", "fireworks/accounts/fw/models/glm-5p2"] },
    }));
    refused("worker.agent", "codex/gpt-5.5", r#"^worker\.agent: codex has no model "gpt-5\.5"\. It takes gpt-6\.1-sol, gpt-6-luna \(from `codex debug models`\)\. Write it after the program: codex/gpt-6\.1-sol\.$"#);
    refused("worker.agent", "codex/gpt-6.1-sl", r"Did you mean gpt-6\.1-sol\?");
    taken("worker.agent", "codex/gpt-6.1-sol");
    taken("worker.agent", "codex/codex-auto-review");
    taken("reviewer.agent", "pi/anthropic/claude-opus-5-5");
    taken("reviewer.agent", "pi/claude-opus-5-5:high");
    taken("reviewer.agent", "pi/fireworks/accounts/fw/models/glm-5p2");
    refused("reviewer.agent", "pi/accounts/fw/models/glm-5p2", r"Did you mean fireworks/accounts/fw/models/glm-5p2\?");
    refused("reviewer.agent", "pi/openai/claude-opus-5-5", r"Did you mean anthropic/claude-opus-5-5\?");
    // A refused value changed nothing.
    assert_eq!(setting_text("reviewer.agent", None), "pi/fireworks/accounts/fw/models/glm-5p2");
}

#[test]
fn claude_s_names_follow_its_own_rule_and_a_pointed_at_provider_is_not_checked() {
    let _w = world();
    for m in ["opus", "sonnet", "haiku", "fable", "opusplan", "default", "opus[1m]", "claude-opus-5-5", "claude-opus-5-5[1m]", "claude-sonnet-4-5-20250929"] { taken("worker.agent", &format!("claude/{m}")); }
    refused("worker.agent", "claude/gpt-5", r#"^worker\.agent: claude has no model "gpt-5"\. It takes .*opus.*claude-opus-5-5.*, and \d+ more: `tern-wingman models claude` lists them all"#);
    refused("worker.agent", "claude/claude-opus-this-model-does-not-exist", r#"claude has no model "claude-opus-this-model-does-not-exist"\. It takes claude-opus-5-5, claude-opus-5, .*Write it after the program: claude/claude-opus-5-5\.$"#);
    refused("worker.agent", "claude/claude-opsu-5-5", r"Did you mean claude-opus-5-5\?");
    refused("worker.agent", "claude/claude-opus-5-5[2m]", r"claude has no model");
    // Pointed at a provider of its own (a gateway, a cloud), its names are that provider's: not checked.
    for env in ["ANTHROPIC_BASE_URL", "CLAUDE_CODE_USE_BEDROCK"] {
        unsafe { std::env::set_var(env, "1") };
        let r = set_value("worker.agent", &json!("claude/us.anthropic.claude-opus-5-5-v1:0"), &Scope::you());
        unsafe { std::env::remove_var(env) };
        assert!(r.is_ok(), "{env}: {:?}", r.err().map(|e| e.msg));
    }
}

#[test]
fn codex_on_a_provider_of_its_own_is_not_checked_against_its_catalog() {
    let w = world();
    let cfg = w.base.join("config.toml");
    unsafe { std::env::set_var("TERN_WINGMAN_CODEX_TOML", &cfg) };
    lists(json!({ "codex": { "taken": ["gpt-6.1-sol"], "shown": ["gpt-6.1-sol"] } }));
    refused("worker.agent", "codex/llama3", r"codex has no model");
    std::fs::write(&cfg, "model_provider = \"ollama\"\n\n[model_providers.ollama]\nname = \"Ollama\"\n").unwrap();
    taken("worker.agent", "codex/llama3");
    unsafe { std::env::remove_var("TERN_WINGMAN_CODEX_TOML") };
}

#[test]
fn codex_s_app_server_names_the_account_it_is_signed_in_with() {
    let page = json!({ "data": [
        { "id": "gpt-6.1-sol", "model": "gpt-6.1-sol", "hidden": false },
        { "id": "gpt-6-luna", "model": "gpt-6-luna", "hidden": false },
        { "id": "codex-auto-review", "model": "codex-auto-review", "hidden": true },
    ] });
    let mut n = tw_flow::agents::models::listed::Names::default();
    server::read_page(&page, &mut n);
    assert_eq!(n.taken, ["gpt-6.1-sol", "gpt-6-luna", "codex-auto-review"], "a hidden one is taken");
    assert_eq!(n.shown, ["gpt-6.1-sol", "gpt-6-luna"], "not shown");
    assert_eq!(server::signin_of(&json!({ "account": { "type": "chatgpt", "planType": "pro" } })), "ChatGPT sign-in (pro plan)");
    assert_eq!(server::signin_of(&json!({ "account": { "type": "apiKey" } })), "API key");
}

#[test]
fn codex_and_claude_levels_are_read_from_the_program_and_a_level_it_does_not_take_is_refused() {
    let _w = world();
    said(json!({
        "codex": { "levels": CODEX_LEVELS, "by": { "gpt-6.1-sol": CODEX_LEVELS, "gpt-6-luna": LUNA } },
        "claude": { "levels": ["low", "medium", "high", "xhigh", "max"], "by": {} },
    }));
    taken("worker.agent", "codex");
    taken("worker.effort", "max");
    taken("worker.effort", "ultra");
    refused("worker.effort", "minimal", r#"^worker\.effort: codex has no effort "minimal": it takes low, medium, high, xhigh, max, ultra, as `codex debug models` lists them \(or default, for its own\)\.$"#);
    refused("worker.effort", "maxx", r"Did you mean max\?");
    // Each model its own: gpt-6-luna has no ultra.
    taken("worker.agent", "codex/gpt-6-luna");
    refused("worker.effort", "ultra", r#"^worker\.effort: codex's gpt-6-luna has no effort "ultra": it takes low, medium, high, xhigh, max, as `codex debug models` lists them"#);
    taken("worker.effort", "max");
    assert_eq!(efforts::levels("codex", "gpt-7", Ask::Kept).unwrap().levels, CODEX_LEVELS);
    taken("reviewer.agent", "claude");
    refused("reviewer.effort", "ultra", r#"claude has no effort "ultra": it takes low, medium, high, xhigh, max, as `claude --help` lists them"#);
}

#[test]
fn opencode_takes_no_effort_when_the_board_starts_it_and_pi_s_levels_fall_back_to_the_table() {
    let _w = world();
    taken("reviewer.agent", "opencode");
    refused("reviewer.effort", "high", r"opencode takes no effort level when the board starts it");
    // Nothing said for pi (not installed, offline): the table's levels, never a refusal of every level.
    taken("worker.agent", "pi");
    taken("worker.effort", "max");
    refused("worker.effort", "banana", r#"pi has no effort "banana""#);
    assert!(efforts::why_not("pi", "", "high", Ask::Fresh).is_none(), "a level in the table is taken");
    // Codex's levels with nothing said: the table's.
    assert_eq!(efforts::levels("codex", "", Ask::Fresh).unwrap().levels, CODEX_LEVELS);
}

#[test]
fn claude_and_codex_auto_mode_and_full_and_ask_flags_are_as_herdr_wingman_has_them() {
    let _w = world();
    assert_eq!(args("claude", with_access("auto")), ["--permission-mode", "auto"]);
    assert_eq!(args("codex", with_access("auto")), ["--approve-for-me", "--no-daemon"]);
    assert_eq!(args("claude", with_access("full")), ["--dangerously-skip-permissions"]);
    assert!(args("claude", with_access("ask")).is_empty());
    assert_eq!(args("codex", with_access("full")), ["--dangerously-bypass-approvals-and-sandbox", "--no-daemon"]);
    assert_eq!(args("codex", with_access("ask")), ["--no-daemon"]);
    assert_eq!(args("claude", with_access("")), ["--dangerously-skip-permissions"], "no access said is full");
    let o = StartOpts { access: "auto".into(), model: "opus".into(), effort: "high".into(), ..Default::default() };
    assert_eq!(flag_args("claude", &o).unwrap(), ["--permission-mode", "auto", "--model", "opus", "--effort", "high"]);
}

#[test]
fn a_program_without_an_auto_mode_is_refused_at_its_start_and_pi_cannot_ask() {
    let _w = world();
    for k in ["pi", "opencode"] {
        let e = refused_start(k, "auto");
        assert!(e.contains(&format!("{k} cannot be started with access \"auto\": it has no auto mode (only claude, codex have one)")), "{e}");
        assert!(e.contains("Set the role's access to full or ask"), "{e}");
    }
    assert!(access_why_not("claude", "auto").is_empty() && access_why_not("codex", "auto").is_empty());
    assert!(access_why_not("pi", "ask").contains("pi cannot do \"ask\": it never asks before it acts"));
    assert!(refused_start("pi", "ask").contains("never asks before it acts"));
}

#[test]
fn a_claude_or_codex_older_than_its_auto_mode_is_refused_with_how_to_put_it_right() {
    let _w = world();
    version("claude", "1.0.0");
    let e = refused_start("claude", "auto");
    assert!(e.contains("claude 1.0.0 has no auto mode: it came in claude 2.1.111"), "{e}");
    assert!(e.contains("Update claude, or set the role's access to full or ask"), "{e}");
    assert!(!too_old("claude", "auto").is_empty());
    assert_eq!(args("claude", with_access("full")), ["--dangerously-skip-permissions"], "full does not care");
    version("codex", "0.1.0");
    assert!(refused_start("codex", "auto").contains("codex 0.1.0 has no auto mode"));
}

fn not_installed(k: &str) {
    let f = tw_flow::store::files::data_dir().join("versions.json");
    let mut all = tw_flow::store::files::read_json(&f).unwrap_or(json!({}));
    all[k] = json!({ "v": "", "at": tw_flow::clock::now(), "found": false });
    tw_flow::store::files::write_json(&f, &all).unwrap();
}

#[test]
fn a_reviewer_the_board_cannot_start_is_refused_and_not_reviewed_on_omp_even_when_it_is_not_installed() {
    let w = world_with(Opts { repo: true, settings: json!({ "reviewer.agent": "claude" }), ..Default::default() });
    not_installed("claude");
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }] }));
    let id = w.add("reviewed by claude");
    delegate(&id);
    let t = settle(&id);
    assert_ne!(t.s("stage"), "approval", "a reviewer the board cannot start must not approve on omp");
    assert!(t.at("fallbacks").at("reviewer").is_null(), "no fallback to omp: {}", t.at("fallbacks"));
    assert!(t.at("failure").to_string().contains("Set the role to omp: the board cannot start claude yet"), "{}", t.at("failure"));
    assert!(calls(&w).iter().all(|c| !(c.starts_with("agent start") && c.contains("--kind omp") && c.contains("-r "))), "{:?}", calls(&w));
}

#[test]
fn a_coordinator_the_board_cannot_start_is_refused_before_its_tab_or_rule_files() {
    let w = world_with(Opts { repo: true, settings: json!({ "coordinator.agent": "claude", "review.when": "never" }), ..Default::default() });
    let home = w.base.join("home-coord");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("TERN_WINGMAN_COORDINATOR_DIR", &home); std::env::remove_var(tw_flow::coordinator::requests::ENV); }
    let so = w.socket.clone();
    let _ = tw_flow::coordinator::requests::send(&w.root, "build a login page", false, "", &so);
    tw_flow::runner::drain_jobs(&|job, id, extra| { tw_flow::jobs::run_job(job, id, extra); });
    let look = tw_flow::coordinator::look::look(&so);
    assert!(look.error.contains("Set the role to omp: the board cannot start claude yet"), "the refusal is the coordinator's error: {}", look.error);
    assert!(w.state().arr("panes").iter().all(|p| !p.at("agent").is_object()), "no agent was started");
    assert_eq!(std::fs::read_dir(&home).map(|d| d.count()).unwrap_or(0), 0, "no rule file was written");
    let calls = calls(&w);
    assert!(calls.iter().all(|c| !c.contains("tab") && !c.starts_with("workspace.create") && !c.starts_with("agent start")), "nothing opened before the refusal: {calls:?}");
}

#[test]
fn a_comparison_whose_reviewer_the_board_cannot_start_is_refused_and_not_run_on_omp() {
    let w = world_with(Opts { repo: true, settings: json!({ "merge.by": "itself", "merge.pr": false, "reviewer.agent": "claude" }), ..Default::default() });
    not_installed("claude");
    w.script(json!({ "worker": [step(1), step(2)], "picker": [{ "comparison": { "pick": "b", "why": "B is smaller.", "attempts": [{ "letter": "A", "note": "Large." }, { "letter": "B", "note": "Small." }] } }] }));
    let id = w.add("Council");
    delegate_with(&id, json!({ "attempts.by": "omp, omp", "attempts.pick": "reviewer" }));
    let t = settle_all(&id);
    assert!(t.at("comparison").s("error").contains("Set the role to omp: the board cannot start claude yet"), "{}", t.at("comparison"));
    assert!(t.at("picked").is_null(), "no attempt was picked by a reviewer on omp: {}", t.at("picked"));
    assert!(calls(&w).iter().all(|c| !(c.starts_with("agent start") && c.contains("-pick "))), "{:?}", calls(&w));
}

#[test]
fn set_and_doctor_say_a_role_on_a_kind_the_board_cannot_start_yet_is_not_run() {
    let _w = world_with(Opts { repo: true, settings: json!({ "reviewer.agent": "claude" }), ..Default::default() });
    let row = tw_flow::store::settings::show::rows(&tw_flow::store::settings::lookup::Scope::default()).into_iter().find(|r| r.name == "reviewer.agent").expect("reviewer.agent is shown");
    assert_eq!(row.note, "the board cannot start claude yet: a task on it is refused; set omp to run it", "{}", row.note);
    let found = tw_flow::doctor::settings::check();
    assert!(found.iter().any(|f| f.problem && f.what.contains("reviewer.agent") && f.what.contains("the board cannot start claude yet")), "{:?}", found.iter().map(|f| f.what.clone()).collect::<Vec<_>>());
    assert!(found.iter().all(|f| f.what != "The agent, model and effort settings are valid"), "a refused start is not valid");
}

#[test]
fn a_worker_queued_on_omp_is_refused_before_a_workspace_once_its_setting_is_a_kind_the_board_cannot_start() {
    // The task takes omp (the setting it read at delegate) and its job has not run yet; the setting changes before it does.
    let w = world_with(Opts { repo: true, ..Default::default() });
    let id = w.add("Queued on omp");
    delegate(&id);
    assert_eq!(tw_flow::store::tasks::get(&id).unwrap().s("agent"), "omp");
    taken("worker.agent", "claude");
    let t = settle(&id);
    assert!(t.at("failure").to_string().contains("cannot start claude yet"), "{}", t.at("failure"));
    assert!(t.at("failure").t("next").contains("Set worker.agent to omp"), "the remedy is for claude, not omp: {}", t.at("failure"));
    assert!(calls(&w).iter().all(|c| !c.starts_with("workspace.create")), "no workspace before the refusal: {:?}", calls(&w));
    assert!(calls(&w).iter().all(|c| !c.starts_with("agent start")), "{:?}", calls(&w));
}

#[test]
fn a_worker_on_a_kind_that_is_neither_installed_nor_startable_is_not_told_to_install_it() {
    let w = world();
    not_installed("claude");
    let id = w.add("On an uninstalled claude");
    tw_flow::store::tasks::patch(&id, |t| { t.put("settings", json!({ "worker.agent": "claude" })); }).unwrap();
    delegate(&id);
    let t = settle(&id);
    let f = t.at("failure").to_string();
    assert!(f.contains("Set worker.agent to omp"), "{f}");
    assert!(!f.contains("Install claude"), "installing does not make claude startable: {f}");
}

#[test]
fn asking_for_a_new_coordinator_on_a_kind_the_board_cannot_start_keeps_the_running_one() {
    let w = world_with(Opts { repo: true, settings: json!({ "coordinator.agent": "omp", "review.when": "never" }), ..Default::default() });
    let home = w.base.join("home-coord-new");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("TERN_WINGMAN_COORDINATOR_DIR", &home); std::env::remove_var(tw_flow::coordinator::requests::ENV); }
    let so = w.socket.clone();
    let _ = tw_flow::coordinator::requests::send(&w.root, "say hi", false, "", &so);
    tw_flow::runner::drain_jobs(&|job, id, extra| { tw_flow::jobs::run_job(job, id, extra); });
    assert!(w.state().arr("panes").iter().any(|p| p.at("agent").is_object()), "the omp coordinator is running");
    let kept = tw_flow::coordinator::state::get(&so).unwrap_or_default();
    let (session, kind) = (kept.s("session").to_string(), kept.at("run").s("kind").to_string());
    assert!(!session.is_empty() && kind == "omp", "the running coordinator has a session and runs omp: {kept:?}");
    let before = calls(&w).len();
    let pick = tw_flow::json::obj(json!({ "kind": "claude", "model": "", "effort": "", "access": "full" }));
    let _ = tw_flow::coordinator::requests::fresh(Some(pick), &so);
    tw_flow::runner::drain_jobs(&|job, id, extra| { tw_flow::jobs::run_job(job, id, extra); });
    let look = tw_flow::coordinator::look::look(&so);
    assert!(look.error.contains("cannot start claude yet"), "{}", look.error);
    assert!(w.state().arr("panes").iter().any(|p| p.at("agent").is_object()), "the running coordinator keeps its pane");
    let now = tw_flow::coordinator::state::get(&so).unwrap_or_default();
    assert_eq!(now.s("session"), session, "the running coordinator keeps its conversation: {now:?}");
    assert_eq!(now.at("run").s("kind"), kind, "and its program");
    let after = calls(&w)[before..].to_vec();
    assert!(after.iter().all(|c| !c.starts_with("pane.close") && !c.starts_with("workspace.close") && !c.starts_with("workspace.create") && !c.contains("tab")), "nothing closed or opened before the refusal: {after:?}");
}
