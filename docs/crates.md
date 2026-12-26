# Crates

Tern Wingman is a Cargo workspace layered by crate. Each crate re-exports the layer below, so code can write
`crate::store` from any layer. Dependencies point down only: `core` <- `flow` <- `board`; the root package uses all three.

- `crates/core` (`tw_core`): data and transport. `store/` (task files, locks), `agents/`, `tern/` (Tern transport), `sys/`
  (OS facade with `unix.rs` and `windows.rs`), `err.rs`, `json.rs`, `clock.rs`.
- `crates/flow` (`tw_flow`): task flow. `delegate/`, `finish/`, `land/`, `coordinator/`, `keeper.rs`, `attempts/`,
  `install/`, `doctor/`, `runner/`, `plan/`, `submit/`, `sync/`, `state.rs`.
- `crates/board` (`tw_board`): UI state and serving. `board/` (state, `update/`, `data.rs`, `job.rs`, `keys`, `prefs`),
  `view/`, `serve.rs`.
- Root package `tern-wingman`: binary plus thin lib. `src/main.rs`, `src/lib.rs`, `src/cli/`.

`scripts/changed-tests.sh` treats `crates/<crate>/src/lib.rs` as a crate root: it names all of that crate's code, so a
change there can reach every test.
