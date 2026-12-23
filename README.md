# Tern Wingman

A Tern-native work board for omp.

## Install

Unpack a release archive and run `tern-wingman install` (it links the plugin in Tern, then open the board from Tern). `tern-wingman update` updates, `tern-wingman update --to <version>` rolls back, `tern-wingman uninstall` removes it, and `tern-wingman doctor` checks the setup. Details, the data boundary and what each step touches: [docs/install.md](docs/install.md). It keeps its own state in `~/.tern-wingman` and never touches herdr-wingman's.

## Build and check

`sh scripts/check.sh` runs `cargo check` over every target, then `cargo test` for the workspace. An optional argument filters the tests by name. The release workflow runs the same script on Windows and Linux, only when a release tag `vX.Y.Z` is pushed, so run it yourself before merging.

[PROVENANCE.md](PROVENANCE.md) names the seed this code was copied from (herdr-wingman v1.0.0) and what changed.

## Release

`sh scripts/licenses.sh` (licence check and `THIRD-PARTY-NOTICES`) then `sh scripts/package.sh` (archive and checksum in `dist/`); the `release` workflow does both on Windows and Linux for a `v<version>` tag. The Rust version is pinned in `rust-toolchain.toml`. Notices for what the program links are in each archive; the code is MIT ([LICENSE](LICENSE)).
