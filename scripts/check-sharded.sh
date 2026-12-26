#!/bin/sh
# Opt-in local test run with process isolation: every test runs in a process of its own, SHARDS of them at a time, and each
# one's output is kept. The steps are those of scripts/check.sh: cargo check --all-targets, the same cargo test binaries
# (each run in its package's folder with the same environment), and the plugin click test. Only the way the tests run
# differs. Not CI: scripts/check.sh stays the standard local check.
# Usage: sh scripts/check-sharded.sh [--quick] [name-filter]
#   --quick uses Cargo's `quick` profile ([profile.quick] in Cargo.toml) for the local edit loop; without it the dev
#   profile is built, as scripts/check.sh does. The final gate is `sh scripts/check.sh`.
#   SHARDS=8 (default) processes at a time. CARGO_TARGET_DIR is namespaced per worktree (scripts/target-dir.sh) and respected.
#   Results: <target>/sharded-tests/results.tsv (status, milliseconds, test name, test binary) and one log per test in
#   <target>/sharded-tests/logs/, where <target> is that namespaced folder (or target/ when unset).
# Exits non-zero when any test fails or does not report back. Runs on Windows (git-bash) and Linux (WSL).
set -eu

tab=$(printf '\t')

# One test, run by xargs below: `check-sharded.sh --one <tasks> <out> <line>`. Writes its result file, prints one line.
if [ "${1:-}" = --one ]; then
  tasks=$2 out=$3 n=$4
  IFS=$tab
  set -- $(sed -n "${n}p" "$tasks")
  unset IFS
  dir=$1 exe=$2 name=$3
  log="$out/logs/$n.log"
  start=$(date +%s%N)
  set +e
  (cd "$dir" && "$exe" --exact "$name" --test-threads=1) > "$log" 2>&1
  code=$?
  set -e
  ms=$(( ($(date +%s%N) - start) / 1000000 ))
  if [ "$code" -eq 0 ] && grep -q '^test result: ok\. 1 passed' "$log"; then status=pass; else status=fail; fi
  printf '%s\t%s\t%s\t%s\n' "$status" "$ms" "$name" "$exe" > "$out/results/$n.tsv"
  printf '%-4s %6s ms  %s\n' "$status" "$ms" "$name"
  exit 0
fi

self=$(cd "$(dirname "$0")" && pwd)/$(basename "$0")
cd "$(dirname "$0")/.."
. scripts/target-dir.sh

# The tests run under the guard that refuses the real board and the old home (never_real.rs), as in scripts/check.sh.
export TERN_WINGMAN_TESTING=1
quick=0
if [ "${1:-}" = "--quick" ]; then
  quick=1
  shift
fi
shards=${SHARDS:-8}
filter=${1:-}
out="${CARGO_TARGET_DIR:-target}"
case "$out" in /*|[A-Za-z]:*) ;; *) out="$PWD/$out" ;; esac
out="$out/sharded-tests"
rm -rf "$out"
mkdir -p "$out/logs" "$out/results"

if [ "$quick" = 1 ]; then
  echo "==> quick profile (local edit loop; the final gate is sh scripts/check.sh)"
  echo "==> cargo check --profile quick --workspace --all-targets"
  cargo check --profile quick --workspace --all-targets
  echo "==> cargo test --profile quick --workspace --no-run (the build of scripts/check.sh)"
  cargo test --profile quick --workspace --no-run --message-format=json-render-diagnostics > "$out/build.json"
else
  echo "==> cargo check --workspace --all-targets"
  cargo check --workspace --all-targets
  echo "==> cargo test --workspace --no-run (the build of scripts/check.sh)"
  cargo test --workspace --no-run --message-format=json-render-diagnostics > "$out/build.json"
fi

# Test binaries: the compiler-artifact lines whose profile is a test build. Each gives its package's folder (where cargo
# runs its tests) and the executable. Paths are JSON strings: backslashes become forward slashes, which git-bash and WSL take.
tasks="$out/tasks.tsv"
bins="$out/binaries.tsv"
: > "$tasks"
: > "$bins"
grep '"executable":"' "$out/build.json" | while IFS= read -r line; do
  profile=$(printf '%s\n' "$line" | sed 's/.*"profile":{\([^}]*\)}.*/\1/')
  case "$profile" in *'"test":true'*) ;; *) continue ;; esac
  exe=$(printf '%s\n' "$line" | sed 's/.*"executable":"\([^"]*\)".*/\1/' | sed 's/\\\\/\//g')
  manifest=$(printf '%s\n' "$line" | sed 's/.*"manifest_path":"\([^"]*\)".*/\1/' | sed 's/\\\\/\//g')
  printf '%s\t%s\n' "${manifest%/Cargo.toml}" "$exe"
done > "$bins"
# A binary that does not list its tests stops the run: its tests must not vanish from the count. Read from a file, not a
# pipe, so the exit below is the script's own.
while IFS=$tab read -r dir exe; do
  list="$out/list-$(basename "$exe").txt"
  if ! ( cd "$dir" && "$exe" --list --format terse > "$list" 2>&1 ); then
    echo "test binary did not list its tests: $exe" >&2; cat "$list" >&2; exit 1
  fi
  sed -n 's/: test$//p' "$list" | while IFS= read -r name; do
    case "$name" in *"$filter"*) printf '%s\t%s\t%s\n' "$dir" "$exe" "$name" ;; esac
  done >> "$tasks"
  n=$(sed -n 's/: test$//p' "$list" | grep -c -F -- "$filter" || true)
  echo "==> $(basename "$exe"): $n tests"
done < "$bins"
total=$(grep -c . "$tasks" || true)
[ "$total" -gt 0 ] || { echo "no test matches \"$filter\"" >&2; exit 1; }
echo "==> $total tests discovered, $shards at a time"

start=$(date +%s)
seq 1 "$total" | xargs -P "$shards" -n 1 sh "$self" --one "$tasks" "$out" | sed 's/^/  /' || true
wall=$(( $(date +%s) - start ))

cat "$out"/results/*.tsv > "$out/results.tsv" 2>/dev/null || : > "$out/results.tsv"
pass=$(awk -F '\t' '$1 == "pass"' "$out/results.tsv" | wc -l | tr -d ' ')
fail=$(( total - pass ))
echo "==> $pass passed, $fail failed of $total in ${wall}s (SHARDS=$shards)"
if [ "$fail" -gt 0 ]; then
  echo "failed:"
  for f in "$out"/logs/*.log; do
    n=$(basename "$f" .log)
    [ -f "$out/results/$n.tsv" ] && grep -q '^pass' "$out/results/$n.tsv" && continue
    name=$(sed -n "${n}p" "$tasks" | cut -f3)
    echo "--- $name ($f)"
    tail -n 20 "$f" | sed 's/^/    /'
  done
  exit 1
fi
echo "==> sh scripts/plugin-click-test.sh (skipped when tern is not on PATH)"
sh scripts/plugin-click-test.sh

if [ "$quick" = 1 ]; then
  echo "check-sharded: ok (quick profile; the final gate is sh scripts/check.sh)"
else
  echo "check-sharded: ok"
fi
