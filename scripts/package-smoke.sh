#!/bin/sh
# Local-only packaging smoke: builds the same program under the package-smoke profile ([profile.package-smoke] in
# Cargo.toml: inherits release, lto = false, codegen-units = 16) and packs the same files as scripts/package.sh plus a
# SMOKE-NOT-FOR-RELEASE.txt marker into dist-smoke/tern-wingman-smoke-NOT-FOR-RELEASE-<version>-<target>.<ext> with a
# .sha256 beside it. Never a release: package.sh stays the release build, dist/ is untouched (so the release workflow,
# which uploads dist/*.zip etc., never sees it), and release-check.sh --dist rejects smoke names and the marker.
# Needs THIRD-PARTY-NOTICES (run scripts/licenses.sh first, or a placeholder for a local smoke).
# CARGO_TARGET_DIR, if set, is namespaced per worktree (scripts/target-dir.sh); the program comes from
# <that folder>/package-smoke/. Usage: sh scripts/package-smoke.sh
set -eu
cd "$(dirname "$0")/.."
. scripts/target-dir.sh

version=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p}' Cargo.toml)
[ -n "$version" ] || { echo "package-smoke: no version in Cargo.toml" >&2; exit 1; }
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*|Windows_NT*) target=windows-x64; exe=tern-wingman.exe; ext=zip ;;
  Linux) target=linux-x64; exe=tern-wingman; ext=tar.gz ;;
  Darwin)
    case "$(uname -m)" in
      arm64|aarch64) target=macos-arm64 ;;
      x86_64) target=macos-x64 ;;
      *) echo "package-smoke: no smoke archive for macOS on $(uname -m)" >&2; exit 1 ;;
    esac
    exe=tern-wingman; ext=tar.gz ;;
  *) echo "package-smoke: no smoke archive for $(uname -s)" >&2; exit 1 ;;
esac
[ -f THIRD-PARTY-NOTICES ] || { echo "package-smoke: THIRD-PARTY-NOTICES is missing: run sh scripts/licenses.sh first" >&2; exit 1; }

echo "==> cargo build --profile package-smoke --locked (local smoke only; not a release)"
cargo build --profile package-smoke --locked
out=dist-smoke
name="tern-wingman-smoke-NOT-FOR-RELEASE-$version-$target"
marker=SMOKE-NOT-FOR-RELEASE.txt
rm -rf "$out/$name" "$out/$name.$ext" "$out/$name.$ext.sha256"
mkdir -p "$out/$name"
cp "${CARGO_TARGET_DIR:-target}/package-smoke/$exe" LICENSE THIRD-PARTY-NOTICES README.md "$out/$name/"
printf '%s\n' "Local packaging smoke built by scripts/package-smoke.sh. Not a release: do not publish, upload or install." > "$out/$name/$marker"

# The program still says the version the archive is named for.
said=$("$out/$name/$exe" --version)
[ "$said" = "tern-wingman $version" ] || { echo "package-smoke: the program says '$said', expected 'tern-wingman $version'" >&2; exit 1; }

echo "==> $out/$name.$ext"
if [ "$ext" = zip ]; then
  "${SYSTEMROOT:-C:/Windows}/System32/tar.exe" -a -cf "$out/$name.$ext" -C "$out/$name" .
else
  COPYFILE_DISABLE=1 tar -czf "$out/$name.$ext" -C "$out/$name" .
fi
if [ "$(uname -s)" = Darwin ]; then sum="shasum -a 256"; else sum=sha256sum; fi
(cd "$out" && $sum "$name.$ext" | sed 's/ \*/  /' > "$name.$ext.sha256")
cat "$out/$name.$ext.sha256"
echo "package-smoke: ok (local smoke only, not a release; archive in $out/)"
