//! The Tern layer: the one place the board reaches Tern's sessions, tabs and panes. The flow asks through `Tern` (api.rs);
//! every call goes through one transport (cli.rs), which answers only from a fake plugin peer until the Tern channel is in.
pub mod api;
pub mod busy;
pub mod cli;
pub mod launched;
pub mod procs;
pub mod turns;
pub use api::Tern;
pub use cli::{TernError, TernRes};
