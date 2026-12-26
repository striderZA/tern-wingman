#!/bin/sh
# Release sanity checks that catch the recurring manual errors: version sources that disagree, a tag that already exists
# or goes backwards, a dirty or unpushed commit, and release assets that are misnamed or fail their checksum.
# Usage: sh scripts/release-check.sh <version>          before tagging: the sources, the tag and the commit
#        sh scripts/release-check.sh <version> --dist   after packaging: the files in dist/ (all platforms you have)
# <version> is X.Y.Z (a leading v is dropped). Runs on Windows (git-bash) and Linux. Changes nothing.
set -eu
cd "$(dirname "$0")/.."

ver=${1:-}; mode=${2:-}
ver=${ver#v}
case "$ver" in
  [0-9]*.[0-9]*.[0-9]*) ;;
  *) echo "usage: sh scripts/release-check.sh <X.Y.Z> [--dist]" >&2; exit 2 ;;
esac
case "$ver" in *[!0-9.]*|*..*) echo "release-check: '$ver' is not X.Y.Z" >&2; exit 2 ;; esac

fail=0
bad() { echo "FAIL: $*" >&2; fail=1; }

# --- The version sources: all four must be the release's version.
cargo=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p}' Cargo.toml)
plugin=$(sed -n 's/^version = "\(.*\)"/\1/p' plugin/plugin.toml | head -n 1)
host=$(sed -n 's/^local VERSION = "\(.*\)"/\1/p' plugin/host.luau | head -n 1)
[ "$cargo" = "$ver" ] || bad "Cargo.toml [workspace.package] version is '$cargo', not $ver"
[ "$plugin" = "$ver" ] || bad "plugin/plugin.toml version is '$plugin', not $ver"
[ "$host" = "$ver" ] || bad "plugin/host.luau VERSION is '$host', not $ver"
# Cargo.lock records every workspace crate at the workspace version; a stale lock fails `cargo build --locked`.
stale=$(awk -v v="$ver" '/^name = "/{n=$3} /^version = "/{ if (n ~ /tern-wingman|tw-/ && $3 != "\"" v "\"") print n " " $3 }' Cargo.lock)
[ -z "$stale" ] || bad "Cargo.lock has a workspace crate not at $ver: $stale"

if [ "$mode" != "--dist" ]; then
  # --- The tag: new, and after the last one.
  if git rev-parse -q --verify "refs/tags/v$ver" >/dev/null; then bad "tag v$ver already exists"; fi
  prev=$(git tag --list 'v[0-9]*.[0-9]*.[0-9]*' | sort -V | tail -n 1)
  if [ -n "$prev" ] && [ "$(printf '%s\n%s\n' "${prev#v}" "$ver" | sort -V | tail -n 1)" != "$ver" ]; then
    bad "v$ver does not come after the last tag $prev"
  fi
  # --- The commit: clean, and the one on the remote's main.
  [ -z "$(git status --porcelain)" ] || bad "the working tree is not clean (the tag is of a commit; commit or stash first)"
  head=$(git rev-parse HEAD)
  if git rev-parse -q --verify refs/remotes/origin/main >/dev/null; then
    main=$(git rev-parse refs/remotes/origin/main)
    [ "$head" = "$main" ] || bad "HEAD ${head%"${head#???????}"} is not origin/main ${main%"${main#???????}"} (git fetch, check out the merged main commit)"
  else
    bad "no origin/main to compare HEAD with (git fetch origin)"
  fi
  [ "$fail" = 0 ] || exit 1
  echo "release-check: ok: v$ver is ready to tag at $(git rev-parse --short HEAD) (previous: ${prev:-none})"
  exit 0
fi

# --- The assets in dist/: named for the version, each with a matching .sha256, SHA256SUMS (if joined) complete.
[ -d dist ] || { echo "release-check: no dist/ (run sh scripts/package.sh)" >&2; exit 1; }
found=0
for t in windows-x64:zip linux-x64:tar.gz; do
  target=${t%%:*}; ext=${t#*:}
  a="dist/tern-wingman-$ver-$target.$ext"
  [ -f "$a" ] || { bad "missing $a (a release needs both platforms: tern-wingman update reads the one for the user's system)"; continue; }
  found=$((found + 1))
  [ -f "$a.sha256" ] || { bad "$a has no .sha256"; continue; }
  want=$(awk '{print $1}' "$a.sha256"); name=$(awk '{print $2}' "$a.sha256")
  [ "$name" = "$(basename "$a")" ] || bad "$a.sha256 names '$name'"
  have=$(sha256sum "$a" | awk '{print $1}')
  [ "$want" = "$have" ] || bad "$a does not match its .sha256"
  # What an archive carries: the program, LICENSE, THIRD-PARTY-NOTICES, README.md.
  list=$("${SYSTEMROOT:-C:/Windows}/System32/tar.exe" -tf "$a" 2>/dev/null || tar -tf "$a")
  list=$(printf '%s' "$list" | tr -d '\r')
  for f in LICENSE THIRD-PARTY-NOTICES README.md; do
    printf '%s\n' "$list" | grep -qx "\(\./\)\{0,1\}$f" || bad "$a lacks $f"
  done
  printf '%s\n' "$list" | grep -qx "\(\./\)\{0,1\}tern-wingman\(\.exe\)\{0,1\}" || bad "$a lacks the program"
  if printf '%s\n' "$list" | grep -qx "\(\./\)\{0,1\}SMOKE-NOT-FOR-RELEASE.txt"; then bad "$a is a local smoke archive, not a release"; fi
done
# The install scripts published beside the archives are the repo's current ones.
for s in install.sh install.ps1; do
  a="dist/$s"; src="scripts/install/$s"
  [ -f "$a" ] || { bad "missing $a (copy scripts/install/$s into dist/)"; continue; }
  cmp -s "$src" "$a" || bad "$a differs from $src"
done
# Nothing in dist/ may be named for another version.
for f in dist/tern-wingman-*; do
  [ -e "$f" ] || continue
  case "$(basename "$f")" in tern-wingman-"$ver"-*) ;; *) bad "$f is not for $ver" ;; esac
done
# SHA256SUMS is exactly the archives' .sha256 lines plus the installers' lines: present, complete, nothing stale.
if [ -f dist/SHA256SUMS ]; then
  have=$(tr -d '\r' < dist/SHA256SUMS | sort)
  want=$(
    for t in windows-x64:zip linux-x64:tar.gz; do cat "dist/tern-wingman-$ver-${t%%:*}.${t#*:}.sha256" 2>/dev/null; done
    for s in install.sh install.ps1; do
      if [ -f "dist/$s" ]; then (cd dist && sha256sum "$s"); fi
    done
  )
  want=$(printf '%s\n' "$want" | sort)
  [ "$have" = "$want" ] || bad "dist/SHA256SUMS is not exactly the .sha256 lines and sha256sum of install.sh, install.ps1"
else
  bad "dist/SHA256SUMS is missing (cd dist && cat *.sha256 > SHA256SUMS && sha256sum install.sh install.ps1 >> SHA256SUMS)"
fi
[ "$fail" = 0 ] || exit 1
echo "release-check: ok: $found archive(s) and install.sh/install.ps1 for $ver in dist/"
