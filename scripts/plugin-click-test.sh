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
  mkdir -p "$pkg/tests" "$tmp/$1/shots" "$tmp/$1/home/settings"
  cp plugin/plugin.toml plugin/window.luau plugin/sidebar.luau plugin/sidebar.css "$pkg/"
  cp "tests/plugin_fixture/$1/host.luau" "$pkg/"
  cp "tests/plugin_fixture/$1/scenario.txt" "$pkg/tests/$1.txt"
  case_dir=$(cd "$tmp/$1" && pwd -W 2>/dev/null || pwd)
  printf '%s' "$case_dir/home" > "$pkg/home.txt"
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
# The panel is a native block. Pane roots are the `section.tn-pane` elements directly under the stage; the focused root is the
# one whose class list holds `on`. Each case runs the same steps in one tab layout: open the panel from the widget, move focus
# to the left pane with a click, open the panel again from the widget (repeat), then click the panel's row, which focuses pane 2.
pane_roots() {
  grep -o '"path":"main#panel>div\.tn-stage[^>]*>section\.tn-pane[^>"]*"' "$1" | sort -u
}
# The focused pane's classes, sorted: the same pane can list its classes in another order between shots.
focused_root() {
  pane_roots "$1" | grep '\.on\(\.\|"\)' | sed 's/.*tn-float-card//' | tr -d '"' | tr '.' '\n' | sort -u | tr '\n' ' '
}
# A pane root of a shot that is shown and focused: on, but not off (a background tab keeps on and adds off).
focused_file_root() {
  pane_roots "$1" | grep 'section\.tn-pane\.file' | grep '\.on\(\.\|"\)' | grep -v '\.off\("\)\?$' | head -n 1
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

prepare settings
run settings
settings_shot=$(shot_of settings opened)
grep -q 'section\.tn-pane\.file' "$settings_shot" || fail "settings: the palette command did not open a file block"
[ -n "$(focused_file_root "$settings_shot")" ] || fail "settings: the palette command did not focus the settings file"
[ -f "$tmp/settings/home/settings/config.json" ] || fail "settings: the settings file was not created"
grep -q '{}' "$tmp/settings/home/settings/config.json" || fail "settings: the created settings file is not empty JSON"
# The scenario returns to the Default tab and runs the palette again with the file already there: it must focus it,
# not leave it in a background tab.
settings_existing=$(shot_of settings again)
[ -n "$(focused_file_root "$settings_existing")" ] || fail "settings: the palette command did not focus an existing settings file"
echo "plugin-click-test: settings: ok"

prepare focus
run focus
before=$(shot_of focus before)
after=$(shot_of focus after)
grep -q 'div\.toast\.receipt' "$after" && fail "focus: a click on a task with an open pane shows a toast"
on_before=$(focused_pane "$before")
on_after=$(focused_pane "$after")
[ "$on_before" != "$on_after" ] || fail "focus: the click did not move focus to the task's pane"
echo "plugin-click-test: focus: ok"

# The sidebar keys bring the sidebar up: from top tabs (the default) a row chord switches to vertical tabs and shows the
# column before moving the cursor; with the sidebar hidden (autohide) the chord shows it again. Shot assertions read the
# html class list and the cursor row's class, not the element text.
prepare hotkey
run hotkey
before=$(shot_of hotkey before)
after_key=$(shot_of hotkey after_key)
hidden=$(shot_of hotkey hidden)
after_hidden_key=$(shot_of hotkey after_hidden_key)
grep -q '"htmlClass":"[^"]*tabs-h' "$before" || fail "hotkey: the case did not start with top tabs"
grep -q '"htmlClass":"[^"]*tabs-v' "$after_key" || fail "hotkey: the next-row chord did not switch to vertical tabs"
grep -q 'tabs-auto' "$after_key" && fail "hotkey: the next-row chord left the sidebar hidden"
grep -q 'button\.wm-task\.wm-cursor' "$after_key" || fail "hotkey: the next-row chord did not move the cursor to the next row"
grep -q 'tabs-auto' "$hidden" || fail "hotkey: the sidebar was not hidden for the second step"
grep -q 'tabs-auto' "$after_hidden_key" && fail "hotkey: the previous-row chord left the sidebar hidden"
grep -q 'button\.wm-repo\.wm-cursor' "$after_hidden_key" || fail "hotkey: the previous-row chord did not move the cursor back"
grep -q 'div\.toast\.receipt' "$after_key" && fail "hotkey: showing the sidebar showed a toast"
echo "plugin-click-test: hotkey: ok"
# $1 case: checks the open added exactly one pane, the click moved focus away, and the repeat open neither added a pane
# nor moved focus off the existing block.
check_repeat_open() {
  prepare "$1"
  run "$1"
  before=$(shot_of "$1" before)
  open=$(shot_of "$1" open)
  other=$(shot_of "$1" other)
  again=$(shot_of "$1" again)
  [ "$(pane_roots "$open" | wc -l)" -eq "$(( $(pane_roots "$before" | wc -l) + 1 ))" ] || fail "$1: opening the block did not add exactly one pane"
  [ "$(focused_root "$open")" != "$(focused_root "$other")" ] || fail "$1: the click on the left pane did not move focus away from the opened block"
  [ "$(pane_roots "$again" | wc -l)" -eq "$(pane_roots "$open" | wc -l)" ] || fail "$1: a repeat open added a duplicate block"
  [ "$(focused_root "$again")" = "$(focused_root "$open")" ] || fail "$1: a repeat open did not focus the existing block"
}
# $1 case: the panel's scenario also checks its row focuses pane 2.
check_panel() {
  check_repeat_open "$1"
  rowfocus=$(shot_of "$1" rowfocus)
  [ "$(focused_root "$rowfocus")" != "$(focused_root "$(shot_of "$1" again)")" ] || fail "$1: the panel row click did not move focus to its pane"
  echo "plugin-click-test: $1: ok"
}
check_panel show
check_panel showhidden
# The board command (Ctrl+Alt+W / plugin.wingman.board) opens one board, and a repeat run focuses it instead of adding one.
check_repeat_open board
echo "plugin-click-test: board: ok"
# The hidden case really hides the side tabs (autohide tucks the column off the window edge).
grep -q 'tabs-auto' "$(shot_of showhidden before)" || fail "showhidden: autohide did not take effect"

echo "plugin-click-test: ok"
