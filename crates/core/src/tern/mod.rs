//! The Tern layer: the one place the board reaches Tern's sessions, tabs and panes. The flow asks through `Tern` (api.rs);
//! every call goes through one transport (cli.rs): the wire to the plugin (wire.rs, link.rs, ops.rs, with the record of what
//! the board owns, reg.rs), the relay for processes that are not `serve` (relay.rs), the Tern command line for the rare
//! tab with no window (fallback.rs), and how an agent is launched in its tab (launch.rs).
pub mod api;
pub mod busy;
pub mod cli;
pub mod fallback;
pub mod inspect;
pub mod launch;
pub mod launched;
pub mod link;
pub mod ops;
pub mod probe;
pub mod procs;
pub mod reg;
pub mod relay;
pub mod spawn;
pub mod turns;
pub mod wire;
pub use api::Tern;
pub use cli::{TernError, TernRes};
