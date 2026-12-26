#!/bin/sh
# The one check command for this repository: `cargo check` over every target, then `cargo test`.
# Usage: sh scripts/check.sh [test-name-filter]
# The optional filter is passed to `cargo test` as its name filter. Runs on Windows (git-bash) and Linux.
# Exits non-zero on the first failing step.
set -eu

cd "$(dirname "$0")/.."
. scripts/target-dir.sh

# The tests run under the guard that refuses the real board and the old home (never_real.rs).
export TERN_WINGMAN_TESTING=1

echo "==> cargo check --workspace --all-targets"
cargo check --workspace --all-targets

echo "==> cargo test --workspace ${1:-}"
if [ -n "${1:-}" ]; then
  cargo test --workspace "$1"
else
  cargo test --workspace
fi

echo "==> sh scripts/plugin-click-test.sh (skipped when tern is not on PATH)"
sh scripts/plugin-click-test.sh

echo "check: ok"
