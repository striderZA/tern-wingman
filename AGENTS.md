# Repository Guidelines

## Project Overview

tern-wingman is a task board that runs inside a Tern block. A Coordinator agent turns typed requests into tasks. Each task gets its own omp agent, git worktree, and branch (`tw/<n>-<slug>`). A second agent reviews the work, and nothing merges without the user's approval (`merge.by you` is the default). It is omp-only and Tern-native. State lives in `~/.tern-wingman` (`TERN_WINGMAN_HOME` overrides), never in `~/.herdr-wingman`. Release targets: Windows x64 and Linux x64.

Language: Rust, edition 2024, pinned to toolchain `1.100.0` (`rust-toolchain.toml`). No Node, Bun, or npm. Ignore the `npm run check` references in older docs and the PR template.

## Architecture & Data Flow

Cargo workspace, layered by crate. Each crate re-exports the layer below, so code can write `crate::store` from any layer:

- `crates/core` (`tw_core`): data and transport. `store/` (task files, locks), `agents/`, `tern/` (Tern transport), `sys/` (OS facade with `unix.rs` and `windows.rs`), `err.rs`, `json.rs`, `clock.rs`.
- `crates/flow` (`tw_flow`): task flow. `delegate/`, `finish/`, `land/`, `coordinator/`, `keeper.rs`, `attempts/`, `install/`, `doctor/`, `runner/`, `plan/`, `submit/`, `sync/`, `state.rs`.
- `crates/board` (`tw_board`): UI state and serving. `board/` (state, `update/`, `data.rs`, `job.rs`, `keys`, `prefs`), `view/`, `serve.rs`.
- Root package `tern-wingman`: binary plus thin lib. `src/main.rs`, `src/lib.rs`, `src/cli/`.

Entry points and runtime:
- `src/main.rs` dispatches on argv[0]. `serve` runs `tw_board::serve::run` over stdin/stdout. That process is the plugin's child. Also `exec`, `turn-ended`, `run` (detached job), `plugin write`, `install|update|uninstall`, `--version`. Anything else goes to `cli::main`.
- `serve` holds a file lock (`hold_lock("serve", 0)`), so only one serve runs per home. It also points fd 1 at null, and writes only through a private copy of stdout (the "wire").
- `plugin/host.luau` is the Tern-side half (protocol 2). It spawns `tern-wingman serve` and relays JSON lines. It holds no board logic. `plugin/plugin.toml`, `window.luau`, `sidebar.luau`, `sidebar.css` are embedded into the binary via `include_str!` (`PLUGIN_FILES` in `src/lib.rs`).

Core pattern: pure state machine plus effects (board).
- `crates/board/src/board/update/mod.rs`: `pub fn update(s: &mut State, ev: Event) -> Vec<Effect>`. It reads no file and makes no Tern call. Add behavior by adding an `Event` variant and handling it there, then returning `Effect`s.
- `serve.rs::drive` applies events, then executes effects (`Run(Job)`, `Load`, `Save`, `Show`, `Osc`, `Bell`, `Close`). Effects that do I/O spawn threads that send results back as events.
- The view is a pure function: `view::view(&State) -> Value`. The view is re-sent only when it changed.
- Each board block has its own `State` in a `HashMap<pane, Board>`. Two repos never share state.

Concurrency: threads and channels only. No tokio or async anywhere.
- `serve.rs::looping` drains `Msg` (In, Bad, Eof, Tick, Done, Loaded) via `recv_timeout(60s)`. A beat thread sends ticks, and a keeper thread runs `tw_flow::keeper::tick_once`.
- `serve.rs::reader` resolves `Res` lines directly through `link.resolve(...)` and does not go through the loop. Keep it that way: the loop may be blocked waiting for that answer.
- `core/src/tern/link.rs::Link` is request/response. `request_for` writes a `req` line and blocks on its own `mpsc` channel with `WAIT_MS = 5000`. `close` fails all pending requests.

Tern transport is a single choke point: `crates/core/src/tern/api.rs`, `pub struct Tern { session }`. Every method goes through `op()` to `cli::call` and returns `TernRes<Value>`. `tern/cli.rs` picks the transport: the wire to the plugin (`link.rs`, `wire.rs`), a relay for non-serve processes (`relay.rs`), or the Tern command line (`fallback.rs`). Match Tern errors by code (`pane_not_found`, `workspace_not_found`) via `TernError`, not by message text.

Durable state is files, not a database:
- `<data>/tasks/<repo>/<n>/` holds `task.json` (the board's view of a task, the whole truth it owns), `inbox.jsonl`, and `artifacts/`. Agent status is read live from Tern, not stored.
- `store/files.rs`: `write_json` writes a temp file then renames it (`write_atomic`). `with_lock_wait` and `hold_lock` take file locks. Nested locking on one thread is detected through a `thread_local` `HELD` set.
- Keeper state: `keeper.json` (heartbeat) and `keeper.log`.

## Key Directories

- `crates/core/src/` shared data, Tern transport, OS facade
- `crates/flow/src/` task lifecycle: one step or part per file in `finish/` and `delegate/`
- `crates/board/src/` board state machine, views, server loop
- `crates/board/tests/snapshots/*.json` view snapshots
- `tests/` single integration test binary: `main.rs` plus about 130 test files, `common/` helpers, `plugin_fixture/` shell fixtures
- `scripts/` POSIX `sh` tooling: check, release, package (release and local smoke), licenses, plugin click test
- `plugin/` Luau host and window files, embedded into the binary
- `docs/` user and maintainer docs

## Development Commands

```sh
sh scripts/check.sh                 # the one check: cargo check --all-targets, cargo test --workspace, plugin click test; prints "check: ok"
sh scripts/check.sh attempts        # same, filtered to test names matching "attempts"
sh scripts/check.sh --quick [filter]  # local edit loop: same check under Cargo's quick profile; the final gate is check.sh without --quick
sh scripts/changed-tests.sh <commit> # which test modules a change reaches, or "all"
sh scripts/check-sharded.sh [--quick] [filter] # opt-in: same build and tests, one process per test, SHARDS=8 at a time; results in target/sharded-tests
cargo test --test main attempts     # one test module (file name), via the single test binary
cargo test --profile quick --test main attempts # the same module in the quick profile for the edit loop
UPDATE_SNAPSHOTS=1 cargo test -p tw-board   # regenerate view snapshots
sh scripts/licenses.sh              # cargo deny + cargo about (THIRD-PARTY-NOTICES)
sh scripts/package.sh               # release build (--locked), dist/ archive + .sha256
sh scripts/package-smoke.sh         # local-only packaging smoke: package-smoke profile, dist-smoke/ (never a release)
sh scripts/release-check.sh X.Y.Z [--dist]
```

Build with `--locked`. `Cargo.lock` is the lockfile and is version 4. Unset `CARGO_TARGET_DIR` builds in each worktree's own `target/`. A set one is namespaced per worktree by the build scripts (`scripts/target-dir.sh`), so worktrees never share a build folder; cargo run by hand does not do this. Raw test runs need `TERN_WINGMAN_TESTING=1`, which `check.sh` sets. Without it the store guard does not protect the real board.

`--quick` uses the existing `[profile.quick]` in `Cargo.toml` for the local edit loop; the full dev check (`sh scripts/check.sh`) stays the final gate and the release profile is unchanged. `sh scripts/package-smoke.sh` packs a local-only smoke archive from `[profile.package-smoke]` (release without LTO, 16 codegen units) and writes only `dist-smoke/`; rules in [docs/testing.md](docs/testing.md#packaging-smoke-local-only). How the runners and profiles work: [docs/testing.md](docs/testing.md).

Stale: `npm run check`, `npm test`, `--since` on `check.sh`, and `.githooks/` do not exist. Do not use them.

## Code Conventions & Common Patterns

- Formatting: rustfmt and clippy defaults (no `rustfmt.toml` or `clippy.toml`). Clippy allows exist only as `#[allow(clippy::too_many_arguments)]` in `crates/flow/src/finish/review.rs` and `review_once.rs`. Do not add new allows without a reason. Shell scripts are POSIX `sh`.
- Limit from the PR checklist: no source file over 300 lines. This is not enforced by a script. Current offenders: `crates/board/src/view/tests.rs` (388) and `crates/board/src/serve.rs` (363).
- Naming: short noun or verb module names (`auto_merge`, `review_once`, `pr_title`). Constants in SCREAMING_CASE. Test files are snake_case by topic, sometimes with `_more`, `_rest`, `_keys` suffixes.
- Module headers: each module starts with a `//!` doc that states what it does and what it does not do. Doc comments are prose that explains rationale. Follow that style.
- Errors: one `tw_core::err::Error { msg, kind }` with `Kind::{Plain, Busy, Refused}` and `type Res<T>`. Use `Error::new`, `Error::refused`, `Error::busy`, or the `fail!` / `refuse!` macros. User-facing outcomes are often structured values, not errors: `Done::say` / `Done::fail` in `board/job.rs`, `Show::state` / `msg` in `flow/src/state.rs`. `.ok()` or `unwrap_or` is used where failure is expected. `unwrap()` in `LazyLock` regex initializers is idiomatic.
- JSON: `tw_core::json` re-exports `json!`, `Value`, and `Obj` (`Map`). Typed reads use the `Js` trait (`task.s("stage")`, `.t`, `.f`, `.i`, `.b`, `.arr`, `.o`); writes use `JsMut`.
- Shared records: `board/state.rs` has `pub type Rec = Arc<Obj>`.
- DI: none. Dependencies are passed as explicit arguments (`link: Arc<Link>`, `tx: Sender<Msg>`), a `Tern` value, or `Opts` structs (`serve::Opts`). Do not add a DI framework or trait-object services.
- Test seams: global toggles, not injected fakes. `TERN_WINGMAN_TESTING=1`, `thread_local` `FAKE` in `core/src/opener.rs`, and the `clock.rs` hooks.
- Layering: Cargo crate dependencies enforce it. core <- flow <- board; a lower crate must never depend on a higher one. UI state changes go through `update()`.

Stale comments to ignore: "crate sw-core", "sw-board" (leftovers from herdr-wingman). Do not copy them.

## Important Files

- `Cargo.toml`: workspace, `[workspace.dependencies]`, `[profile.quick]` (fast local builds), `[profile.release]` (opt-level s, LTO, strip), `autotests = false`, single `[[test]] name = "main"`
- `rust-toolchain.toml`: pins 1.100.0
- `src/main.rs`, `src/lib.rs`: entry points and embedded plugin files
- `crates/board/src/board/update/mod.rs`: the pure state machine
- `crates/board/src/serve.rs`: effect execution and the main loop
- `crates/core/src/tern/api.rs`, `link.rs`, `cli.rs`: Tern transport
- `crates/core/src/store/`: task files, locks, `never_real.rs` guard
- `crates/core/src/err.rs`, `json.rs`: error and JSON helpers
- `plugin/host.luau`, `plugin/plugin.toml`: Tern-side plugin (VERSION must match)
- `deny.toml`, `about.toml`: license allow-list (MIT, Apache-2.0, BSD-2/3, ISC, Unicode-3.0, Unicode-DFS-2016, Zlib, CC0-1.0, 0BSD); wildcards denied
- `.gitattributes`: forces every `scripts/**/*.sh` (including `scripts/install/*.sh`) to LF. Do not change this. CRLF breaks the scripts.
- `.github/workflows/release.yml`: runs only on tags `v[0-9]+.[0-9]+.[0-9]+`. GitHub Actions is currently switched off, so releases follow `docs/releasing.md` by hand.

## Runtime/Tooling Preferences

- Runtime: Rust 1.100.0 only. Package manager: Cargo, using `Cargo.lock`.
- Host: Windows x64 is primary; Linux x64 is the other release target. Scripts run under git-bash on Windows.
- Version must match in `Cargo.toml` `[workspace.package]` (0.3.3), `plugin/plugin.toml`, `plugin/host.luau` (`local VERSION`), and workspace crates in `Cargo.lock`. `scripts/release-check.sh` enforces this.
- Windows-only deps (`sysinfo`, `windows-sys`) are gated by `[target.'cfg(windows)'.dependencies]` in `crates/core/Cargo.toml`.
- `tern-sdk = "0.2.0"` comes from crates.io. Tern must be at least 1.0.1 (`cx.hosts:send`).
- Install and home: `~/.tern-wingman`. Never read or write `~/.herdr-wingman`. A home inside a `.herdr-wingman` folder is refused.
- Windows install must run at the same elevation as the Tern window.

## Testing & QA

- Framework: std `#[test]` only. No proptest, insta, mockall, or rstest. Dev-deps: `tern-sdk`, `chrono`, `regex`, `serde_json`, `libc`.
- Layout: unit tests inline under `#[cfg(test)]` or in `tests.rs` files. Integration tests: one binary, `tests/main.rs`. A new test file needs a `mod` line there. Subdirectory modules use `#[path = "store/cache.rs"]`.
- Helpers in `tests/common/`: `world()` / `world_with(Opts{...})` builds a temp board with a git repo and optional bare origin, and sets HOME, XDG, and TERN_WINGMAN env vars. `World` cleans up on `Drop`. `FakePeer` (`peer.rs`) fakes the Tern CLI. `script.rs` plays scripted agent turns. `gh.rs`, `opener.rs`, `procs.rs` are fakes.
- Concurrency: all tests share one process and take the `ONE` mutex through `one_at_a_time()` (`tests/common/mod.rs`) if they set env. Keep that lock in any new test that touches env.
- Fast env knobs set by tests: `TERN_WINGMAN_SETTLE_MS=0`, `TERN_WINGMAN_POLL_MS=20`, `TERN_WINGMAN_NO_KEEPER=1`, `TERN_WINGMAN_NO_SWEEP=1`, `TERN_WINGMAN_NO_MODEL_LIST=1`. Pin time with `tw_flow::clock::set(None)`.
- Tests are in-process. They do not call real models, Tern, or GitHub.
- Snapshots: regenerate with `UPDATE_SNAPSHOTS=1 cargo test -p tw-board`. A missing snapshot panics with that instruction.
- `scripts/check.sh` runs `plugin-click-test.sh` against `tests/plugin_fixture/*`. It skips silently with exit 0 when `tern` is not on PATH, so a skip is not a pass.
- Coverage: no tool and no gate. Do not claim coverage numbers.
- Verification bar (PR template): paste actual command output. "Tests pass" alone is not verification.
- PR checklist (`.github/PULL_REQUEST_TEMPLATE.md`): key chords only in `crates/flow/src/board/keys.rs`; settings only in `crates/core/src/store/settings_list.rs`; regenerate `docs/keys.md` and `docs/settings.md` when those change; no report or review output committed. Ignore its npm and `tests/frames/` references.

## Commits & Branches

- Conventional Commits, lowercase type, optional scope, PR number suffix on squash merge: `feat: verify repository setup (#35)`. Types seen: feat, fix, chore, ci, docs, build, refactor, perf, test.
- Branch names: `feat/<issue>-<slug>`, `fix/<issue>-…`, `docs/<issue>-…`.
- Task branches made by the product: `tw/<n>-<slug>`.
