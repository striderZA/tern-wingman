# Tern Wingman

A Tern-native work board for omp.

## Build and check

`sh scripts/check.sh` runs `cargo check` over every target, then `cargo test` for the workspace. An optional argument filters the tests by name. CI runs the same script on Windows and Linux.

[PROVENANCE.md](PROVENANCE.md) names the seed this code was copied from (herdr-wingman v1.0.0) and what changed.
