//! What the pieces share: the task's git, sending text to its agent, and the turn it handled. One area per file.
pub mod chat;
pub mod git;
pub mod handled_turn;
pub mod pr_cli;
pub mod send;
pub mod talk;
pub mod task;
