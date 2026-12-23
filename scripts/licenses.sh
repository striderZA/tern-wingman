#!/bin/sh
# The licence check of a release: every linked crate is under an allowed licence (deny.toml), and THIRD-PARTY-NOTICES is
# written from the same list (about.toml, about.hbs). Needs cargo-deny and cargo-about (`cargo install cargo-deny --locked`, `cargo install cargo-about --locked --features cli`).
# Usage: sh scripts/licenses.sh [output-file]   (default: THIRD-PARTY-NOTICES in the repo's top folder; not committed)
set -eu
cd "$(dirname "$0")/.."
out="${1:-THIRD-PARTY-NOTICES}"
echo "==> cargo deny check licenses"
cargo deny --locked check licenses bans
echo "==> cargo about generate -> $out"
cargo about generate --locked --fail -o "$out" about.hbs
echo "licenses: ok"
