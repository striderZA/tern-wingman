<h1 align="center">Tern Wingman</h1>

<h3 align="center">A work board for omp agents, inside Tern</h3>

<p align="center">Tern Wingman is a task board that lives in a Tern block. You type what needs doing and the board's Coordinator turns it into tasks. Each task runs as an omp agent in its own Tern tab and git worktree, is checked and reviewed by a second agent, and waits for your yes before it merges. The board shows what needs you, what is ready to approve and what is still working.</p>

<p align="center"><img src="assets/tern-wingman-launch.gif" width="88%" alt="Animation: you tell the Coordinator what you want, it adds tasks that each get an omp agent in its own Tern tab and worktree, a reviewer checks each one, and the board groups them as needs you, ready to approve and working, with nothing merging until you say yes" /></p>

<p align="center"><sub>✓&nbsp;MIT&nbsp;licensed &nbsp; ✓&nbsp;Runs&nbsp;on&nbsp;your&nbsp;machine,&nbsp;no&nbsp;hosted&nbsp;service &nbsp; ✓&nbsp;Windows&nbsp;x64&nbsp;and&nbsp;Linux&nbsp;x64&nbsp;releases,&nbsp;Tern&nbsp;1.0.1+</sub></p>

Tern Wingman is **Tern-native and omp-only**: it needs Tern and omp, and starts no other agent program. It is a separate project from herdr-wingman and keeps its own state in `~/.tern-wingman`; it never reads or writes herdr-wingman's `~/.herdr-wingman`. See [Why this project](#why-this-project).

## What the board does

The board is the overview and the remote control; Tern and omp do the work.

- **One list, in the order that matters.** Tasks sit in groups: `needs you`, `ready to approve`, `working`, `to do` and `done`, with a filter row (All, Needs you, Working, Ready, To do, Done, Automations, Pinned) that counts them. Each row shows its agent, state, review round and pull request.
- **Each task gets its own omp agent.** The Coordinator turns what you type into one task or several. Every task starts omp in its own Tern tab, on its own branch in its own git worktree (`tw/<n>-<slug>` by default), with the task and the board's rules. Your checkout is never touched.
- **Nothing merges unseen.** A finish commits the work, merges main in, runs the repo's check, opens a draft pull request (when the repo has an `origin` and `merge.pr` is on) and has a second omp agent review it. A failed check or review goes back to the agent; passing work waits for your `Ctrl+L`. A keeper keeps the flow going while the board block is closed, as long as Tern's daemon runs.

Want more control? Ask for a plan first (`plan.approve`), several attempts and one kept (`attempts.by`), limits on time and tokens (`limit.time`, `limit.tokens`), or automations that add tasks on a schedule. See [settings and automation](docs/settings.md).

## Open the board in three steps

1. **Install.** Linux: `curl -fsSL https://github.com/striderZA/tern-wingman/releases/latest/download/install.sh | sh`. Windows (PowerShell): `powershell -ExecutionPolicy ByPass -c "irm https://github.com/striderZA/tern-wingman/releases/latest/download/install.ps1 | iex"`. Or unpack the [release](https://github.com/striderZA/tern-wingman/releases) archive for your platform and run `tern-wingman install`. It links the plugin in Tern. You need Tern 1.0.1+, omp and git.
2. **Open the board.** In a Tern window on a git repository, press `Ctrl+Alt+W` (or pick "Open Wingman board" from the command palette). It opens beside the focused pane, in that pane's folder. This is how the board was opened in the live runs in [checked-on-tern.md](checked-on-tern.md).
3. **Type what needs doing.** `Enter` has the Coordinator make it a task, `Ctrl+S` puts an agent on the one you select, and `?` shows every key.

[Getting started](docs/get-started.md) has the same steps with the details; [Install, update, roll back, uninstall](docs/install.md) covers what each step touches.

## Documentation

| | |
|---|---|
| [Install, update, roll back, uninstall](docs/install.md) | prerequisites, the home folder, release archives, `doctor` |
| [Getting started](docs/get-started.md) | your first task, from install to merge |
| [The board and the Coordinator](docs/board.md), [Keys](docs/keys.md) | the list, shortcuts, chat, the CLI, every key |
| [How work gets done](docs/how-work-gets-done.md) | from task to review and merge |
| [Settings and automation](docs/settings.md) | every setting that matters, access defaults, automations |
| [Troubleshooting](docs/troubleshooting.md) | `doctor`, common failures |
| [Checked on Tern](checked-on-tern.md), [PROVENANCE](PROVENANCE.md) | what was observed on a real Tern, and where the code came from |

## Updating

```bash
tern-wingman update              # the latest release, checked against its SHA256SUMS
tern-wingman update --to 0.1.0   # a given version; one still kept in ~/.tern-wingman/bin is switched to without fetching
```

`update` needs the GitHub CLI (`gh`, signed in). A failed update installs the previous version again. Details: [install.md](docs/install.md#update).

## Building from source

```bash
sh scripts/check.sh              # cargo check over every target, then cargo test for the workspace
sh scripts/check.sh <filter>     # only tests whose name matches
sh scripts/licenses.sh           # licence check and THIRD-PARTY-NOTICES
sh scripts/package.sh            # the archive and its checksum in dist/
```

The Rust version is pinned in `rust-toolchain.toml`; the release is built `--locked`. The `release` workflow (`.github/workflows/release.yml`) is meant to run the check, licences and packaging on Windows and Linux when a tag `vX.Y.Z` is pushed, but GitHub Actions is currently switched off for the repository, so nothing runs automatically: run `scripts/check.sh` before merging, and run the three scripts above to build a release by hand. The version in `Cargo.toml`, `plugin/plugin.toml` and `plugin/host.luau` must be the same. More: [install.md](docs/install.md#building-a-release).

## Questions

**Do I need to know how to code?** You need a terminal, Tern, omp and git. Everything changes by asking the Coordinator, from the task's settings page (`Ctrl+E`) or with `tern-wingman set`; you never edit the program's files. `gh` (signed in) is needed for pull requests on GitHub and for `update`; `bb` for Bitbucket Server. Rust only if you build it yourself.

**Which platforms?** Release archives exist for Windows x64 (`.zip`) and Linux x64 (`.tar.gz`). Windows is where the board was run against a real Tern ([checked-on-tern.md](checked-on-tern.md), which also lists what is only covered by tests); on Linux the code builds and the check passed, but linking and running against a real Tern is not verified. There is no macOS release.

**What permissions do the agents get?** Full access by default, so a task never waits on a prompt nobody sees: omp runs with `--auto-approve`. The agent can do anything you can; the rules and the review are guidance, not a sandbox. Set `worker.access ask` (and `reviewer.access`, `coordinator.access`) and omp runs with `--approval-mode always-ask`. omp has no auto mode, so `auto` is refused.

**Will it touch my branches or my checkout?** Only what it made. Each task has a worktree and a branch (`workspace.branch`, default `tw/{n}-{slug}`). The board merges main into those branches, sends a real conflict back to the task's agent, and merges only on your yes (`merge.by you`, the default). Finished tasks are cleaned up (`workspace.cleanup`); see [how work gets done](docs/how-work-gets-done.md).

**Does it send my work to a hosted service?** No. The board keeps its files in `~/.tern-wingman/` on your machine (plus a cache in `~/.cache/tern-wingman`, or under `$XDG_CACHE_HOME`, and a how-to skill in omp's agent folder) and talks to your local Tern. omp still uses its own model provider as usual.

**Is that enough safety?** The guards are soft: nothing merges without your yes by default, and agents still have a shell. Turn on `worker.access ask`, a plan first and limits for more.

## Why this project

Tern Wingman was started from herdr-wingman v1.0.0, which is itself a fork of [Shepherdr](https://github.com/eliasstravik/shepherdr) by Elias Stravik; all are MIT licensed. Here the Herdr integration is replaced by a Tern plugin and the agent adapters by omp alone. [PROVENANCE.md](PROVENANCE.md) lists what was copied and what changed. State is separate: `~/.tern-wingman` here, `~/.herdr-wingman` there, so both can be installed side by side.

Thanks to Elias Stravik for the board this is built on. Notices for what the program links are in each archive; the code is MIT ([LICENSE](LICENSE)).
