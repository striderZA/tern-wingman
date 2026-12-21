//! The board's state and update: one plain record of what it shows (`board/state.rs`) and one function that takes it
//! and an event to the next (`board/update/`). The screen and runtime are not seeded.
// The board reads the flow and core modules through the crate root, as flow does with core.
pub use tw_flow::*;
pub use serde_json::json;
pub mod board;
pub mod view;
pub mod serve;
