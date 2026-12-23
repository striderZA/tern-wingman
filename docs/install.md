# Install, update, roll back, uninstall

New here? [Getting started](get-started.md) walks through install to first merge; [troubleshooting](troubleshooting.md) covers `doctor` and common failures.

Tern Wingman keeps its data in one home folder, `~/.tern-wingman` (`TERN_WINGMAN_HOME` names another). It never reads or
writes herdr-wingman's home (`~/.herdr-wingman`), launcher, configuration or Herdr plugin; a home inside a `.herdr-wingman`
folder is refused by every command here.

Outside the home: the plugin's link in Tern, the how-to skill in omp's agent folder, and a cache in `$XDG_CACHE_HOME/tern-wingman` (else `~/.cache/tern-wingman`). `uninstall` does not remove the cache; delete it by hand if you want it gone.

Needs: Tern 1.0.1 or newer (older Terns, such as 0.9.60, lack `cx.hosts:send`, which the plugin's window half needs; `doctor` says so), omp, git. The GitHub CLI (`gh`, signed in) for `update` from a release. On Windows, PowerShell 7 (`pwsh`) for the one-line installer.

## Install

Install the newest release with one command:

Linux:

```
curl -fsSL https://github.com/striderZA/tern-wingman/releases/latest/download/install.sh | sh
```

Windows (PowerShell 7):

```
pwsh -ExecutionPolicy ByPass -c "irm https://github.com/striderZA/tern-wingman/releases/latest/download/install.ps1 | iex"
```

The scripts download the release archive and `SHA256SUMS`, verify the checksum, unpack the archive, and run its
`tern-wingman install`. `--version X.Y.Z` (Linux) or `-Version X.Y.Z` (Windows) pins a release; `--window KEY` /
`-Window KEY` and `--no-link` / `-NoLink` are passed to `tern-wingman install`, and `--dry-run` / `-DryRun` downloads and
verifies without installing.

Or download the archive for your platform (`tern-wingman-<version>-windows-x64.zip` or `…-linux-x64.tar.gz`) from the
[releases](https://github.com/striderZA/tern-wingman/releases), unpack it and run, from the unpacked folder:

```
tern-wingman install
```

It does four things, none of them outside the home except the plugin's link in Tern and the skill:

1. keeps the program as `~/.tern-wingman/bin/<version>/` (with LICENSE and THIRD-PARTY-NOTICES);
2. writes the plugin package that matches that version to `~/.tern-wingman/plugin/<version>/`, naming that program;
3. runs `tern plugin link <dir>` (add `--window KEY` for the Tern window whose daemon should take it; `--no-link` prints the
   command instead). Linking reloads the plugin, so the window starts the new `serve`;
4. writes the how-to skill omp's agents read (`skills/tern-wingman/SKILL.md` in omp's agent folder).

On Windows, Tern keeps one daemon for normal processes and another for elevated ones: run `install` from a shell of the same
elevation as the Tern window. `tern-wingman doctor` says which daemon a shell reaches and checks the rest.

A task's omp agent gets its turn-end hook as an extension of its own launch (`-e`); omp's global configuration is not changed.

## Update

```
tern-wingman update                # the latest release of striderZA/tern-wingman
tern-wingman update --to 0.1.1
tern-wingman update --archive FILE --sha256 HEX      # an archive you have, no network
```

The release's archive is checked against its `SHA256SUMS` before it is kept (a wrong checksum keeps nothing), unpacked to
`bin/<version>/`, asked for its version, and then *its own* `install` runs: binary and plugin always match. If that install
fails, the version that was installed is installed again and the command says so.

The data has a schema number (`install.json`). When an update moves it, the data and settings are first copied to
`backups/<time>-schema<N>/`.

## Roll back

```
tern-wingman update --to 0.1.0
```

A version whose program is still in `bin/` is switched to without fetching: its plugin is written and linked again. If the
schema was moved since, the newest backup of the older schema is restored; the newer data is saved in `backups/` first. With no
such backup the rollback is refused and nothing changes. Data written after the update, in the newer schema, is therefore in the
backup, not in the rolled-back board.

## Uninstall

```
tern-wingman uninstall [--yes]
```

Runs `tern plugin unlink wingman`, removes the skill (only the file the installer wrote), and after a prompt removes the whole
home folder: tasks, settings, reports and the board's worktrees. Only a home that `install` made (it has `install.json`) is
removed. On Windows the running program cannot delete itself: if the command says a file was left, delete it by hand.
Repositories keep their git history; `git worktree prune` clears the entries of removed worktrees.

## Building a release

`scripts/check.sh` (the full check), `scripts/licenses.sh` (cargo-deny allows only MIT-compatible licences; cargo-about writes
`THIRD-PARTY-NOTICES`), `scripts/package.sh` (the archive and its `.sha256` in `dist/`). The Rust version is pinned in
`rust-toolchain.toml` and the build is `--locked`. GitHub Actions is currently switched off for this repository, so run the three scripts by hand. When it is on, the `release` workflow does the same on Windows and Linux for a `v<version>` tag
and publishes the archives and install scripts with a joined `SHA256SUMS`. The version in `Cargo.toml`, `plugin/plugin.toml` and `plugin/host.luau`
must be the same (a test checks it).
