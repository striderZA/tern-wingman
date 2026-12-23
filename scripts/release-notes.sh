#!/bin/sh
# Draft release notes from the merged changes since the previous tag, in the format of docs/release-notes-template.md.
# The merged pull requests come from git history (first-parent commit subjects; a squash-merged pull request keeps its "(#N)"), so nothing is kept by hand twice.
# Usage: sh scripts/release-notes.sh <version> [previous-tag] [> notes.md]
# Writes Markdown to stdout. Edit the draft (highlights, compatibility, known issues), then use it as the release body.
# Runs on Windows (git-bash) and Linux. Changes nothing.
set -eu
cd "$(dirname "$0")/.."
ver=${1:-}; ver=${ver#v}
[ -n "$ver" ] || { echo "usage: sh scripts/release-notes.sh <X.Y.Z> [previous-tag]" >&2; exit 2; }
prev=${2:-$(git tag --list 'v[0-9]*.[0-9]*.[0-9]*' | sort -V | grep -vx "v$ver" | tail -n 1)}
[ -n "$prev" ] || { echo "release-notes: no previous tag" >&2; exit 1; }
git rev-parse -q --verify "refs/tags/$prev" >/dev/null || { echo "release-notes: no tag $prev" >&2; exit 1; }
slug=$(git remote get-url origin 2>/dev/null | sed -e 's#\.git$##' -e 's#.*github.com[:/]##')

list() { # list <subject-regex>: "* subject" lines of the merged changes whose type matches
  git log --first-parent --no-merges --format='%s' "$prev..HEAD" | grep -E "$1" |
    sed -E 's/^[a-z]+(\([^)]*\))?!?: //; s/^/* /' || true
}
other() {
  git log --first-parent --no-merges --format='%s' "$prev..HEAD" | grep -Ev '^(feat|fix)(\([^)]*\))?!?: ' |
    sed -E 's/^[a-z]+(\([^)]*\))?!?: //; s/^/* /' || true
}
block() { out=$(cat); if [ -n "$out" ]; then printf '%s\n' "$out"; else echo "* None."; fi; }

cat <<NOTES
## Highlights

<!-- 2-4 sentences or bullets: what a user gains in $ver. Delete this comment. -->

## New

$(list '^feat(\([^)]*\))?!?: ' | block)

## Fixes

$(list '^fix(\([^)]*\))?!?: ' | block)

## Other changes

$(other | block)

## Compatibility

<!-- Supported platforms (Windows x64, Linux x64), the Tern and omp versions this was checked with, and any changed settings, files or wire protocol. -->

## Upgrade and rollback

Upgrade: \`tern-wingman update\` (or \`tern-wingman update --to $ver\`).
Roll back: \`tern-wingman update --to ${prev#v}\`; the previous program stays in \`~/.tern-wingman/bin\` and is switched to without a download.

## Known issues

<!-- Open problems a user can hit, with a workaround; "None known." if there are none. -->

## Assets

Each archive carries the program, LICENSE, THIRD-PARTY-NOTICES and README.md. Verify with \`SHA256SUMS\`.

**Full changelog**: https://github.com/${slug:-OWNER/REPO}/compare/$prev...v$ver
NOTES
