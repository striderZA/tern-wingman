#!/bin/sh
# Regression test for the Wingman sidebar's row click (WNG-49, issue #33). Needs Tern on PATH; skips otherwise.
# Each case in tests/plugin_fixture/<case>/ is a stub host half (answers the sidebar request with canned data) and a
# scenario. The package is assembled in a temp dir from the shipped plugin/ files (plugin.toml, window.luau, sidebar.luau,
# sidebar.css), so the click dispatch under test is the shipped code. Shots record each element's class and rect, not
# its text, so the assertions read classes: a toast is div.toast.receipt, a focused pane is section.tn-float-card.on.
# Usage: sh scripts/plugin-click-test.sh
set -eu

cd "$(dirname "$0")/.."

if ! command -v tern >/dev/null 2>&1; then
  echo "plugin-click-test: tern is not on PATH; skipped"
  exit 0
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# The package for case $1 in $tmp/$1/pkg; the scenario runs there with its shots in $tmp/$1/shots.
prepare() {
  pkg="$tmp/$1/pkg"
  mkdir -p "$pkg/tests" "$tmp/$1/shots"
  cp plugin/plugin.toml plugin/window.luau plugin/sidebar.luau plugin/sidebar.css "$pkg/"
  cp "tests/plugin_fixture/$1/host.luau" "$pkg/"
  cp "tests/plugin_fixture/$1/scenario.txt" "$pkg/tests/$1.txt"
}

# Runs case $1's scenario, failing with its log when the scenario fails.
run() {
  tern plugin test "$tmp/$1/pkg" "$tmp/$1/pkg/tests/$1.txt" --out "$tmp/$1/shots" >"$tmp/$1/log" 2>&1 || {
    cat "$tmp/$1/log"
    echo "plugin-click-test: $1: scenario failed"
    exit 1
  }
}

# The shot file of step $2 in case $1.
shot_of() {
  find "$tmp/$1/shots" -name "$2.layout.json" | head -n 1
}

fail() {
  echo "plugin-click-test: $1"
  exit 1
}

# The selector of the focused pane's section in a shot: the one whose class list ends in or holds `on`.
focused_pane() {
  grep -o 'section\.tn-pane\.tn-float-card[.a-z-]*' "$1" | sort -u | grep -E '\.on(\.|$)' | head -n 1
}

prepare nopane
run nopane
nopane=$(shot_of nopane nopane)
grep -q 'div\.toast\.receipt' "$nopane" || fail "nopane: a task with no open tab shows no toast"
grep -q 'button\.wm-task\.wm-cursor' "$nopane" || fail "nopane: the click did not move the cursor to the task"
echo "plugin-click-test: nopane: ok"

prepare stale
run stale
grep -q 'div\.toast\.receipt' "$(shot_of stale stale)" || fail "stale: a task whose pane is closed shows no toast"
echo "plugin-click-test: stale: ok"

prepare focus
run focus
before=$(shot_of focus before)
after=$(shot_of focus after)
grep -q 'div\.toast\.receipt' "$after" && fail "focus: a click on a task with an open pane shows a toast"
on_before=$(focused_pane "$before")
on_after=$(focused_pane "$after")
[ "$on_before" != "$on_after" ] || fail "focus: the click did not move focus to the task's pane"
echo "plugin-click-test: focus: ok"

# The Wingman panel is a native block, opened from the widget with horizontal tabs (the sidebar is not shown). The first click
# adds one pane; a repeat click focuses that pane, so the layout is unchanged (no duplicate panel). The layout lists every
# element of the layout, shown or not, so the counts are of the pane sections.
prepare show
run show
show_before=$(shot_of show before)
show_after=$(shot_of show after)
show_again=$(shot_of show again)
panes() {
  grep -o '"path":"[^"]*section[^"]*"' "$1" | sort -u | wc -l
}
[ "$(panes "$show_after")" -gt "$(panes "$show_before")" ] || fail "show: clicking the Wingman widget did not open the panel"
[ "$(panes "$show_again")" -eq "$(panes "$show_after")" ] || fail "show: a repeat click opened a duplicate panel"
echo "plugin-click-test: show: ok"

echo "plugin-click-test: ok"
