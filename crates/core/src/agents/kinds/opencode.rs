//! OpenCode: its kind row as herdr-wingman had it (flags, models, access, resume). Only the row is here: its conversation
//! and turn end are not ported, so the board does not start it (adapter::ready). OpenCode 2's full-screen app takes no
//! `-m`, and herdr-wingman starts it on its model through opencode_v2.rs; that is not ported, so OpenCode 2 is not started.
use super::{Kind, Models, Read, BASE, NO_MODELS};

pub static KINDS: &[Kind] = &[
    Kind { name: "opencode", integration: "opencode", model: &["-m", "{}"],
        models: Models { list: &["models"], read: Read::Lines, example: "opencode/anthropic/claude-opus-5-5", ..NO_MODELS }, access_full: &["--auto"], resume: &["--session", "{}"], rules_file: Some("AGENTS.md"),
        checked: "herdr-wingman: flags from opencode --help 1.18.34; WNG-37 saw `opencode run --help` and `models` on 1.18.34 (Windows); not re-checked on Tern", ..BASE },
];
