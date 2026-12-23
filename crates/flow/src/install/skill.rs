//! The how-to skill omp's agents read (`tern-wingman` in omp's skills folder): what the board is and which commands an agent
//! of a task may run. Written by `install`, removed by `uninstall` only while it is the file this program wrote.
use std::path::PathBuf;

const MARK: &str = "<!-- written by tern-wingman install -->";
const TEXT: &str = r#"---
name: tern-wingman
description: Report progress to the Tern Wingman work board and use its commands (tern-wingman report, describe, list, add) from a task's worktree.
---
<!-- written by tern-wingman install -->
# Tern Wingman

Tern Wingman is the work board that started you on a task. Its program is `tern-wingman`.

- `tern-wingman report <id> --state working|blocked|done|error [--kind question|permission|auth] [--msg TEXT]` says how the task stands. Use `blocked` with a `--kind` when you need the person.
- `tern-wingman describe <id> <text>` writes the task's description.
- `tern-wingman list` shows the board's tasks; `tern-wingman add <title>` adds one.
- `tern-wingman help` lists every command.

The task id is in `TERN_WINGMAN_ID` while you work on a task. Write your closing note where the board's first message says.
"#;

pub fn file() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_default();
    crate::agents::skills::omp::agent_dir(&crate::store::files::user_home(), &cwd).join("skills").join("tern-wingman").join("SKILL.md")
}
pub fn write() -> std::io::Result<PathBuf> {
    let f = file();
    if let Some(d) = f.parent() { std::fs::create_dir_all(d)?; }
    std::fs::write(&f, TEXT)?;
    Ok(f)
}
/// Removes the skill when it is ours; says whether it did.
pub fn remove() -> bool {
    let f = file();
    if !std::fs::read_to_string(&f).is_ok_and(|t| t.contains(MARK)) { return false; }
    let _ = std::fs::remove_file(&f);
    if let Some(d) = f.parent() { let _ = std::fs::remove_dir(d); }
    true
}
