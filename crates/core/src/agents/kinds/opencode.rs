//! OpenCode: kind row carried from herdr-wingman (flags, models, access, resume). Only the row is here: its conversation and
//! turn end are not ported, so the board does not start it (adapter::ready); a task that would start it is refused.
//! What Tern checked is the row's `checked` text. OpenCode 2's full-screen app takes no `-m`; herdr-wingman starts it on its
//! model through opencode_v2.rs, which is not ported, so OpenCode 2 is not started.
use super::{Kind, Models, Read, BASE, NO_MODELS};

pub static KINDS: &[Kind] = &[
    Kind { name: "opencode", model: &["-m", "{}"],
        models: Models { list: &["models"], read: Read::Lines, example: "opencode/anthropic/claude-opus-5-5", ..NO_MODELS }, access_full: &["--auto"], resume: &["--session", "{}"], rules_file: Some("AGENTS.md"),
        checked: "-m, --auto, -s/--session read from opencode run --help on 1.18.34; `opencode models` lists the names (about 25 s here, over the 10 s list budget: see the report); it takes no effort flag in this row (--variant is described as a reasoning effort, not taken); no start yet (adapter not ready)", ..BASE },
];
