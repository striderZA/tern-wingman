//! Claude Code, Codex and pi: kind rows carried from herdr-wingman (flags, models, efforts, access, sessions). Only the
//! rows are here: their turn-end hook, conversation reader, reopen and trust are not ported, so the board does not start
//! them (adapter::ready). A setting that names one is valid; a task that would start one is refused with the reason.
//! What Tern checked is each row's `checked` text (flags and levels read from each CLI's own help or catalog).
use super::{EffortsRead, Kind, Login, Models, Read, BASE, NO_MODELS};

pub static KINDS: &[Kind] = &[
    Kind { name: "claude", min_version: "2.1.296", efforts: &["low", "medium", "high", "xhigh", "max"], access_full: &["--dangerously-skip-permissions"],
        // Auto mode: a classifier checks each action, runs the safe ones and stops the risky ones (access.rs).
        access_auto: Some((&["--permission-mode", "auto"], "2.1.111")),
        tokens: true, rules_file: Some("CLAUDE.md"), reads_turn: true, model: &["--model", "{}"],
        // Claude Code has no command that lists its models: its short names (each the newest of its kind) and the
        // full names Claude Code 2.1.301 knows. `[1m]` after one asks for the long context. On a cloud or a gateway
        // of its own (models/listed.rs `own_provider`) its names are that provider's, and not checked.
        models: Models { aliases: &["default", "fable", "opus", "sonnet", "haiku", "opusplan"], known: CLAUDE_MODELS, suffix: &["[1m]"], example: "claude/claude-opus-5-5", ..NO_MODELS },
        effort: &["--effort", "{}"], resume: &["--resume", "{}"], session: &["--session-id", "{}"], standing: &["--append-system-prompt-file", "{}"],
        login: Some(Login { status: &["auth", "status"], how: "claude auth login" }),
        checked: "flags --resume, --session-id, --permission-mode, --dangerously-skip-permissions read from claude --help on 2.1.300 and 2.1.358; --effort levels read from the same help; model names from the table, not a list command; no start yet (adapter not ready)", ..BASE },
    // --no-daemon: a shared Codex background server of another version shows a restart dialog that the board reads as
    // idle, so a prompt would be typed into it. Each agent runs on its own instead. Codex before 0.156.0 has no shared
    // server and no such flag (HP-11).
    Kind { name: "codex", min_version: "0.160.0", efforts: &["low", "medium", "high", "xhigh", "max", "ultra"], efforts_read: EffortsRead::Catalog, access_full: &["--dangerously-bypass-approvals-and-sandbox", "--no-daemon"], access_ask: Some(&["--no-daemon"]),
        // Auto review: its own reviewer approves or refuses each request for approval, in its workspace-write sandbox.
        access_auto: Some((&["--approve-for-me", "--no-daemon"], "0.147.0")),
        fast: true, tokens: true, rules_file: Some("AGENTS.md"), since: &[("--no-daemon", "0.156.0")], reads_turn: true, model: &["-m", "{}"],
        models: Models { list: &["debug", "models"], read: Read::Catalog, server: &["app-server"], example: "codex/gpt-6.1-sol", ..NO_MODELS },
        effort: &["-c", "model_reasoning_effort=\"{}\""], resume: &["resume", "{}"],
        login: Some(Login { status: &["login", "status"], how: "codex login" }),
        checked: "top-level codex --help on 0.162.1 and 0.180.0 names --no-daemon, --approve-for-me, -c and -m; model and effort lists read from `codex debug models --bundled` (0.162.1 and 0.180.0); the account list (app-server) needs a login, not run; no start yet (adapter not ready)", ..BASE },
    // pi never asks before running something: it has no `ask`.
    Kind { name: "pi", min_version: "1.1.0", efforts: &["off", "minimal", "low", "medium", "high", "xhigh", "max"], access_ask: None,
        tokens: true, rules_file: Some("AGENTS.md"), reads_turn: true, model: &["--model", "{}"], effort: &["--thinking", "{}"],
        // pi/<provider>/<model>; `:high` after it is a thinking level of its own.
        models: Models { list: &["--list-models"], read: Read::Table, suffix: &[":"], example: "pi/anthropic/claude-opus-5-5", ..NO_MODELS },
        resume: &["--session-id", "{}"], session: &["--session-id", "{}"], standing: &["--append-system-prompt", "{}"],
        checked: "--model, --thinking, --session-id, --append-system-prompt read from pi --help on 1.5.2; --thinking levels from the same help; the model list (--list-models) is empty without a login and pi has no launchable .exe on Windows, so names are not checked here; no start yet (adapter not ready)", ..BASE },
];
/// Claude Code's full model names, newest first; a new one is one more entry.
const CLAUDE_MODELS: &[&str] = &[
    "claude-fable-5-1", "claude-fable-5", "claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5", "claude-opus-5", "claude-sonnet-5",
    "claude-opus-4-8", "claude-opus-4-7", "claude-opus-4-6", "claude-sonnet-4-6", "claude-opus-4-5", "claude-opus-4-5-20251101",
    "claude-sonnet-4-5", "claude-sonnet-4-5-20250929", "claude-haiku-4-5", "claude-haiku-4-5-20251001", "claude-opus-4-1", "claude-opus-4-1-20250805",
    "claude-opus-4-0", "claude-opus-4-20250514", "claude-sonnet-4-0", "claude-sonnet-4-20250514",
];
