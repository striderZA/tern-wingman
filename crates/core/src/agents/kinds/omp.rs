//! The one program the board starts: omp (oh-my-pi). Its arguments are the ones `omp --help` names (v19.7.1, the version
//! the spike ran, checked-on-tern.md). The turn-end hook is a one-file extension passed with `-e` (adapter.rs); the
//! conversation is read from omp's session file (read_turn.rs, read_tokens.rs).
//!
//! Access: `full` is `--auto-approve`; `ask` is `--approval-mode always-ask`, said outright so a `yolo` in the user's own
//! config does not decide it. It has no auto mode, so `auto` is refused (access.rs). Trust: omp has no per-folder trust
//! dialog (nothing in `omp --help`, its config or its extension API names one), so there is nothing to mark for a
//! new worktree. Efforts: the levels its `--help` names for `--thinking`, `persistent` among them; the row is the fallback.
use super::{EffortsRead, Kind, BASE};

pub static KINDS: &[Kind] = &[
    Kind { name: "omp", min_version: "19.7.1", efforts: &["off", "minimal", "low", "medium", "high", "xhigh", "max", "persistent", "auto"], efforts_read: EffortsRead::Help,
        access_full: &["--auto-approve"], access_ask: Some(&["--approval-mode", "always-ask"], ),
        tokens: true, reads_turn: true,
        rules_file: Some("AGENTS.md"), model: &["--model", "{}"], effort: &["--thinking", "{}"], resume: &["--resume", "{}"], session: &["--session-id", "{}"],
        standing: &["--append-system-prompt", "{}"],
        checked: "the Tern spike on omp 19.7.1: start, resume, a prompt answered and the turn states (checked-on-tern.md); the extension and the session reader on 19.7.1 session files", ..BASE },
];
