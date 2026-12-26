#!/bin/sh
# The one check command for this repository: `cargo check` over every target, then `cargo test`.
# Usage: sh scripts/check.sh [--quick] [test-name-filter]
#   --quick uses Cargo's `quick` profile ([profile.quick] in Cargo.toml) for the local edit loop.
#   The final gate is `sh scripts/check.sh` without --quick: the dev profile, as CI runs it.
# The optional filter is passed to `cargo test` as its name filter. Runs on Windows (git-bash) and Linux.
# Exits non-zero on the first failing step.
set -eu

cd "$(dirname "$0")/.."
. scripts/target-dir.sh

quick=0
if [ "${1:-}" = "--quick" ]; then
  quick=1
  shift
fi
filter=${1:-}

# The tests run under the guard that refuses the real board and the old home (never_real.rs).
export TERN_WINGMAN_TESTING=1

if [ "$quick" = 1 ]; then
  echo "==> quick profile (local edit loop; run sh scripts/check.sh without --quick as the final gate)"
  echo "==> cargo check --profile quick --workspace --all-targets"
  cargo check --profile quick --workspace --all-targets
  echo "==> cargo test --profile quick --workspace${filter:+ $filter}"
  if [ -n "$filter" ]; then
    cargo test --profile quick --workspace "$filter"
  else
    cargo test --profile quick --workspace
  fi
else
  echo "==> cargo check --workspace --all-targets"
  cargo check --workspace --all-targets
  echo "==> cargo test --workspace${filter:+ $filter}"
  if [ -n "$filter" ]; then
    cargo test --workspace "$filter"
  else
    cargo test --workspace
  fi
fi

echo "==> sh scripts/plugin-click-test.sh (skipped when tern is not on PATH)"
sh scripts/plugin-click-test.sh

if [ "$quick" = 1 ]; then
  echo "check: ok (quick profile; run sh scripts/check.sh without --quick for the final gate)"
else
  echo "check: ok"
fi
