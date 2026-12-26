# Building and testing

[AGENTS.md](../AGENTS.md) lists the commands; this page explains the local profiles and test runners.

## The full check (final gate)

`sh scripts/check.sh` builds and tests the workspace under Cargo's dev profile: `cargo check --workspace --all-targets`,
`cargo test --workspace`, then `scripts/plugin-click-test.sh` (skipped when `tern` is not on PATH). This is the final gate
before finishing a change, and the command CI runs. It prints `check: ok`.

## Quick edit loop

`sh scripts/check.sh --quick [filter]` runs the same check under Cargo's `quick` profile (`[profile.quick]` in
`Cargo.toml`: it inherits `dev`, turns debug info off and builds dependencies at `opt-level = 1`). It is for local
iteration only; it does not replace the dev-profile final gate. The filter is passed to `cargo test` as a test-name
filter:

```sh
sh scripts/check.sh --quick target_dir_script   # quick profile, matching tests only
cargo check --profile quick --workspace --all-targets
cargo test --profile quick --test main attempts # quick profile, one test module
```

The shipping release profile is unchanged: `scripts/package.sh` builds `--release --locked` as before.

## Packaging smoke (local only)

`sh scripts/package-smoke.sh` checks the packaging path without a release build. It builds the same program under
`[profile.package-smoke]` (inherits `release`, but `lto = false` and `codegen-units = 16`) and writes
`dist-smoke/tern-wingman-smoke-NOT-FOR-RELEASE-<version>-<target>.<zip|tar.gz>` with a `.sha256` and a
`SMOKE-NOT-FOR-RELEASE.txt` marker inside. It never touches `dist/`, and the release workflow only uploads from `dist/`.
`release-check.sh --dist` rejects smoke names and archives carrying the marker, so a smoke archive cannot pass as a
release. It still needs `THIRD-PARTY-NOTICES` (`sh scripts/licenses.sh`, or a placeholder for a smoke). `package.sh`
remains the only release build.

`sh scripts/check-sharded.sh --quick [filter]` builds under `quick` too and runs every matching test in a process of its
own. Without `--quick`, both scripts use the dev profile.

## Test runners and helpers

- `sh scripts/check-sharded.sh [--quick] [filter]` runs each matching test in its own process, `SHARDS` (default 8) at a
  time; results go to `<target>/sharded-tests/results.tsv`, with one log per test in `logs/`.
- `sh scripts/changed-tests.sh <commit>` prints the test modules a change since `<commit>` reaches, one per line, or
  `all` when it cannot tell (stderr says why).
- `cargo test --test main <module>` runs one test module through the single integration test binary.

Tests run under `TERN_WINGMAN_TESTING=1` (set by the check scripts), which keeps them out of the user's real board.
