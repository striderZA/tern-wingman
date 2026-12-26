#!/bin/sh
# Builds the release archive for this platform into dist/: the program (built --locked, with the pinned Rust of
# rust-toolchain.toml), LICENSE, THIRD-PARTY-NOTICES (run scripts/licenses.sh first) and README.md, as
# tern-wingman-<version>-<target>.zip (Windows) or .tar.gz (Linux, macOS: macos-arm64, macos-x64), with <archive>.sha256 beside it. The release workflow joins the
# .sha256 files into the release's SHA256SUMS, which `tern-wingman update` checks. Runs on Windows (git-bash), Linux and macOS.
# CARGO_TARGET_DIR, if set, is namespaced per worktree (scripts/target-dir.sh) and the program is taken from there. Usage: sh scripts/package.sh
set -eu
cd "$(dirname "$0")/.."
. scripts/target-dir.sh

version=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p}' Cargo.toml)
[ -n "$version" ] || { echo "package: no version in Cargo.toml" >&2; exit 1; }
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*|Windows_NT*) target=windows-x64; exe=tern-wingman.exe; ext=zip ;;
  Linux) target=linux-x64; exe=tern-wingman; ext=tar.gz ;;
  Darwin)
    case "$(uname -m)" in
      arm64|aarch64) target=macos-arm64 ;;
      x86_64) target=macos-x64 ;;
      *) echo "package: no release for macOS on $(uname -m)" >&2; exit 1 ;;
    esac
    exe=tern-wingman; ext=tar.gz ;;
  *) echo "package: no release for $(uname -s)" >&2; exit 1 ;;
esac
[ -f THIRD-PARTY-NOTICES ] || { echo "package: THIRD-PARTY-NOTICES is missing: run sh scripts/licenses.sh first" >&2; exit 1; }

echo "==> cargo build --release --locked"
cargo build --release --locked
name="tern-wingman-$version-$target"
rm -rf "dist/$name" "dist/$name.$ext" "dist/$name.$ext.sha256"
mkdir -p "dist/$name"
cp "${CARGO_TARGET_DIR:-target}/release/$exe" LICENSE THIRD-PARTY-NOTICES README.md "dist/$name/"

# The program says the version the archive is named for.
said=$("dist/$name/$exe" --version)
[ "$said" = "tern-wingman $version" ] || { echo "package: the program says '$said', expected 'tern-wingman $version'" >&2; exit 1; }

echo "==> $name.$ext"
if [ "$ext" = zip ]; then
  # bsdtar, which the update command unpacks with too (Windows 10 and later ship it).
  "${SYSTEMROOT:-C:/Windows}/System32/tar.exe" -a -cf "dist/$name.$ext" -C "dist/$name" .
else
  # COPYFILE_DISABLE keeps macOS' tar from adding ._* AppleDouble members; other systems ignore it.
  COPYFILE_DISABLE=1 tar -czf "dist/$name.$ext" -C "dist/$name" .
fi
if [ "$(uname -s)" = Darwin ]; then sum="shasum -a 256"; else sum=sha256sum; fi
(cd dist && $sum "$name.$ext" | sed 's/ \*/  /' > "$name.$ext.sha256")
cat "dist/$name.$ext.sha256"
echo "package: ok"
