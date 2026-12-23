//! The crate tw-flow (crates/flow), on tw-core: the flow of a task (delegating, the finish line, landing), the keeper and
//! what it runs, and automations. Which crate holds what, and why: PROVENANCE.md.
pub use tw_core::*;

pub mod actions;
pub mod after;
pub mod attempts;
pub mod automations;
pub mod coordinator;
pub mod delegate;
pub mod doctor;
pub mod exec;
pub mod finish;
pub mod flow;
pub mod hook;
pub mod install;
pub mod housekeeping;
pub mod jobs;
pub mod keeper;
pub mod land;
pub mod leftovers;
pub mod limits;
pub mod names;
pub mod notify;
pub mod plan;
pub mod remote;
pub mod runner;
pub mod shown;
pub mod tabs;
pub mod state;
pub mod status_kept;
pub mod submit;
pub mod sync;
pub mod turn;

/// The board's keys (a message names a key). sw-board's `board` module passes them on.
pub mod board {
    pub mod keys;
    pub mod remap;
}
