//! The one program the board starts: omp (oh-my-pi). Its arguments are the ones `omp --help` names (v19.7.1, the version
//! the spike ran, checked-on-tern.md). It has no turn-end hook and no conversation reader here, so its Kind has neither.
use super::{EffortsRead, Kind, BASE};

pub static KINDS: &[Kind] = &[
    Kind { name: "omp", efforts: &["off", "minimal", "low", "medium", "high", "xhigh", "max", "persistent", "auto"], efforts_read: EffortsRead::Help,
        access_full: &["--auto-approve"],
        rules_file: Some("AGENTS.md"), model: &["--model", "{}"], effort: &["--thinking", "{}"], resume: &["--resume", "{}"], session: &["--session-id", "{}"],
        standing: &["--append-system-prompt", "{}"],
        checked: "the Tern spike on omp 19.7.1: start, resume, a prompt answered and the turn states (checked-on-tern.md)", ..BASE },
];
