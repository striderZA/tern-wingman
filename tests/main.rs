//! The one test program: every file in tests/ is a module of it, one `mod` line each in its place in the list, so cargo
//! compiles and links the tests once. What the files share is declared once, at the top (common). Herdr-free tests only.
mod common;
mod agent_helpers;
mod agent_versions;
mod auto_merge_line;
mod automations_condition;
mod automations_firing;
mod check_again;
mod check_progress;
mod detached_jobs;
mod disk_space_kept;
mod disk_space_sweep;
mod endings;
mod gate_rest;
mod helpers;
mod merge;
mod platform_shell;
mod pull_requests_title;
mod remerge;
mod store_rest;
