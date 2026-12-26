# Releasing Tern Wingman (maintainer runbook)

One procedure, runnable by hand on a maintainer's machines. GitHub Actions is currently disabled for this repository, so the
manual path below is the normal one. The tag workflow (`.github/workflows/release.yml`) is an **optional** alternative for when
Actions is re-enabled (see the last section). Never do both for one version.

Published releases are the source of `tern-wingman update`: it fetches `tern-wingman-<version>-<target>.<zip|tar.gz>` and checks
it against `SHA256SUMS`. Names and the checksum file are therefore a contract, not a style.

## Version sources

The release version `X.Y.Z` is set in these places, and all must equal it at the tagged commit:

| Source | Field |
| --- | --- |
| `Cargo.toml` | `[workspace.package] version` |
| `Cargo.lock` | the workspace crates (`tern-wingman`, `tw-*`), updated by `cargo build` |
| `plugin/plugin.toml` | `version` |
| `plugin/host.luau` | `local VERSION` |

Tests take the version from `CARGO_PKG_VERSION`, so no other file needs editing; if `sh scripts/check.sh` fails after a bump on a hard-coded old version, that is a bug to fix before releasing.

The git tag is `vX.Y.Z`; the archive names, `--version` output (`tern-wingman X.Y.Z`) and the release title (`Tern Wingman X.Y.Z`)
derive from it. `sh scripts/release-check.sh X.Y.Z` validates the sources, `package.sh` validates `--version` against the archive name.
The release notes are generated from git history (below); there is no CHANGELOG file to keep in step.

## Procedure

Prerequisites: Rust of `rust-toolchain.toml`, `cargo-deny`, `cargo-about`, `gh` (logged in), git-bash on Windows. Linux archives
must be built on Linux (a Linux machine, VM or WSL); Windows archives on Windows.

1. **Bump the version** in a normal pull request: the four sources above (run `cargo build` to refresh `Cargo.lock`). Merge it.
2. **Pick the commit.** The tag goes on the merged `main` commit holding the bump, nothing later and nothing local:
   `git fetch origin && git checkout --detach origin/main`. Then
   `sh scripts/release-check.sh X.Y.Z` — fails on disagreeing versions, an existing or non-increasing tag, a dirty tree, or HEAD not being `origin/main`.
3. **Check** (on each platform you package on): `sh scripts/check.sh`.
4. **Licences and notices**: `sh scripts/licenses.sh` (cargo-deny, then writes `THIRD-PARTY-NOTICES`; not committed).
5. **Package** (on Windows and on Linux): `sh scripts/package.sh` → `dist/tern-wingman-X.Y.Z-windows-x64.zip` /
   `…-linux-x64.tar.gz`, each with a `.sha256`. Copy the Linux files into the same `dist/` as the Windows ones.
6. **Attach the installers and join checksums**: `cp scripts/install/install.sh scripts/install/install.ps1 dist/`, then
   `cd dist && cat *.sha256 > SHA256SUMS && sha256sum install.sh install.ps1 >> SHA256SUMS`, then
   `sh scripts/release-check.sh X.Y.Z --dist` (both platform archives present and named for the version, checksums match,
   archives hold the program, LICENSE, THIRD-PARTY-NOTICES, README.md, `dist/install.sh` and `dist/install.ps1` equal the
   repo's scripts, and `SHA256SUMS` is exactly the `.sha256` lines plus the installers' lines).
   Both archives and both installers are required.
7. **Draft the notes**: `sh scripts/release-notes.sh X.Y.Z > dist/notes.md` (previous tag is found automatically; pass one as second argument to override).
   The script fills New / Fixes / Other from the merged pull requests since the previous tag. Hand-write only the Highlights, Compatibility and
   Known issues (format: `docs/release-notes-template.md`), and delete the placeholder comments. Do not copy the lists anywhere else.
8. **Tag** the checked commit and push only the tag:
   `git tag -a vX.Y.Z -m "Tern Wingman X.Y.Z" && git push origin vX.Y.Z`.
   (Only with Actions disabled: a pushed tag would start the optional workflow otherwise.)
9. **Create a draft release** and review it before anyone sees it:
   `gh release create vX.Y.Z dist/*.zip dist/*.tar.gz dist/SHA256SUMS dist/install.sh dist/install.ps1 --verify-tag --draft --title "Tern Wingman X.Y.Z" --notes-file dist/notes.md`
   Review the draft on GitHub: title, notes render, no placeholders, both archives, both installers and `SHA256SUMS` present, sizes sensible.
10. **Publish**: `gh release edit vX.Y.Z --draft=false --latest`.
11. **Verify after publishing** (on a scratch home, not your working install):
    - `gh release view vX.Y.Z --json assets -q '.assets[].name'` lists the two archives, `SHA256SUMS`, `install.sh` and `install.ps1`.
    - `gh release download vX.Y.Z -D $TMPDIR/v && cd $TMPDIR/v && sha256sum -c SHA256SUMS` passes.
    - `curl -fsSL https://github.com/striderZA/tern-wingman/releases/latest/download/install.sh | sh` installs on a scratch home.
    - Unpack the archive for your platform; `./tern-wingman --version` says `tern-wingman X.Y.Z`.
    - `tern-wingman update` from the previous version reaches X.Y.Z, and `tern-wingman doctor` is clean.

## Dry run

Steps 2–7 change nothing remote and can be rehearsed any time with the real version (step 2 then fails on purpose if the tag
exists or the tree is dirty; the `--dist` check is independent). Set `CARGO_TARGET_DIR` to keep the build out of the repo;
`package.sh` honours it, but puts the build in `$CARGO_TARGET_DIR/<worktree>-<cksum>/` (`scripts/target-dir.sh`): the exe is
`<that folder>/release/tern-wingman.exe` and the archive is in `dist/` of the worktree. For a quick local check of the
packaging path only, `sh scripts/package-smoke.sh` builds the `package-smoke` profile (no LTO, 16 codegen units) into
`dist-smoke/tern-wingman-smoke-NOT-FOR-RELEASE-…`; that archive is never a release and `release-check.sh --dist` rejects
it. Do not run steps 8–10 for a rehearsal.

## Recovering from a partial failure

Rule: **never move or reuse a published tag; never re-upload different bytes under a version people may have installed.**
Decide by how far it got.

| State | Fix |
| --- | --- |
| A check or package step failed (before the tag) | Fix on a branch, merge, restart at step 2. Nothing public exists. |
| Tag pushed, no release | If the tag is wrong: `git push origin :refs/tags/vX.Y.Z && git tag -d vX.Y.Z`, fix, restart. If the tag is right: continue at step 9. |
| Draft created, assets wrong or missing | Draft is invisible: `gh release upload vX.Y.Z <file> --clobber`, or `gh release delete vX.Y.Z` and redo step 9. Rebuild `SHA256SUMS` from the final files. |
| Published, an asset or `SHA256SUMS` is bad | `gh release edit vX.Y.Z --draft` to hide it at once, repair as above, republish. If anyone could have downloaded the bad files, instead go to the next row. |
| Published, the program is broken | Leave the tag. Fix forward as `X.Y.(Z+1)` through the whole procedure; in the bad release's notes add a Known issues line pointing to the fix. Users roll back with `tern-wingman update --to <previous>`. |
| Notes wrong | `gh release edit vX.Y.Z --notes-file notes.md` at any time. |

## Optional: the tag workflow (only if Actions is re-enabled)

`release.yml` runs on a pushed `vX.Y.Z` tag: it checks the tag equals the `Cargo.toml` version, runs `scripts/check.sh`,
`scripts/licenses.sh`, `scripts/package.sh` on Windows and Linux, attaches `install.sh` and `install.ps1`, joins `SHA256SUMS`,
and creates the release (published immediately, with `--generate-notes`). To use it: do steps 1–3 and 7, push the tag (step 8), let it run, then replace the generated notes with
`gh release edit vX.Y.Z --notes-file notes.md` and do step 11. Skip steps 4–6 and 9–10. Re-enabling Actions and any change to the workflow are separate decisions.
