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

## Getting started

**You need:** Tern 1.0.1 or newer, omp (on your `PATH`, signed in to its provider), git, and Windows x64 or Linux x64. For pull requests on GitHub and for `update`, `gh` signed in (on a Bitbucket Server repo, `bb` instead).

1. **Install.** One command downloads the latest release, verifies its checksum and runs the installer.

   Linux:

   ```sh
   curl -fsSL https://github.com/striderZA/tern-wingman/releases/latest/download/install.sh | sh
   ```

   Windows (PowerShell 7):

   ```powershell
   pwsh -ExecutionPolicy ByPass -c "irm https://github.com/striderZA/tern-wingman/releases/latest/download/install.ps1 | iex"
   ```

   Or unpack the [release](https://github.com/striderZA/tern-wingman/releases) archive for your platform and run `tern-wingman install` from the unpacked folder. The installer keeps the program in `~/.tern-wingman/bin/<version>/`, links the plugin in Tern and writes the how-to skill omp's agents read. Put that program folder on your `PATH` (or call it by its full path).

2. **Check the setup.** `tern-wingman doctor` checks Tern, the plugin, omp and the home folder, and changes nothing.

3. **Open the board.** In a Tern window whose tab is on a git repository, press `Ctrl+Alt+W` (or pick "Open Wingman board" from the command palette). The board opens beside the focused pane, in that pane's folder. This is how it was opened in the live runs in [checked-on-tern.md](checked-on-tern.md).

4. **Add a task and merge it.** Type what needs doing and press `Enter`; the Coordinator turns it into tasks. `Ctrl+S` puts an agent on the task you select, `?` shows every key. When the work is finished, checked, reviewed and awaiting you, select it under `ready to approve` and press `Ctrl+L` to merge.

[Getting started](docs/get-started.md) has these steps in detail, including the CLI; [Install, update, roll back, uninstall](docs/install.md) lists what each step touches.

## Ask an agent to set it up

The Coordinator is a full omp agent with the board's commands in its rules, so setup is a sentence rather than a file edit. Type it in the board's text box, or from a shell:

```sh
tern-wingman coordinator tell "set my-app's check command to npm test and make it show me a plan first"
```

It makes the change and says what it did. `tern-wingman show [--repo NAME]` shows the resulting values and where each came from.

Suggestions:

- **Register a project.** A repo joins the board the first time the board or a command sees it: open the board in its folder (`Ctrl+Alt+W`), or name the folder when asking for a task — *"add a task to update the README in ~/dev/my-app."* A short key too: *"give my-app the key APP"* (`repo.key`).
- **Set the repo's check command.** *"In my-app the check is `npm test`; set `check.command` so work only counts as done when it passes."* Passing the repo's own check is what proves work done; with no check command, review alone gates the merge.
- **Pick the reviewer's model.** *"Review my-app's work with `omp/<model>`"* (`reviewer.agent`). Ask the board for the exact name (`tern-wingman models omp`) instead of guessing; the same works for `worker.agent` and `coordinator.agent`.
- **Prepare each worktree.** *"For my-app, copy `.env` into each worktree and run `npm ci` before the agent starts"* (`workspace.include`, `workspace.setup`), plus `workspace.teardown` for cleanup when the worktree is removed.
- **Plan first, limits, several attempts.** *"Always show me the plan before anything builds in my-app"* (`plan.approve you`), *"never more than two hours or two million tokens on a task"* (`limit.time`, `limit.tokens`), *"try this one three ways and let me choose"* (`attempts.by 3`, for that task).
- **Merge policy.** *"In my-app, merge by itself once review and checks pass"* (`merge.by itself`), or *"always wait for my yes"* (the default `merge.by you`). *"Run at most two agents at once"* is `board.agents`, for the whole board.
- **Schedules and reactions.** *"Every Monday at nine, check my-app's outdated dependencies"* or *"after every merge, update the changelog"* — these are automations (`automations`), not tasks.
- **Standing notes for the Coordinator.** *"Tell me which setting you changed, in one line"* — kept in `coordinator.instructions`; the next message tells a running Coordinator its rules changed, and a fresh one reads them at start.

Settings are read nearest answer first: the task, then your entry for that repo, then your own default, then the repo's `.tern-wingman.json`, then the built-in. Say *"for everything"* to change your default and *"for my-app"* to change only that repo.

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
sh scripts/check.sh --quick <filter> # local edit loop under Cargo's quick profile; check.sh without --quick is the final gate
sh scripts/licenses.sh           # licence check and THIRD-PARTY-NOTICES
sh scripts/package.sh            # the archive and its checksum in dist/
sh scripts/package-smoke.sh      # local-only smoke archive in dist-smoke/ (never a release)
```

The Rust version is pinned in `rust-toolchain.toml`; the release is built `--locked`. The `release` workflow (`.github/workflows/release.yml`) is meant to run the check, licences and packaging on Windows and Linux when a tag `vX.Y.Z` is pushed, but GitHub Actions is currently switched off for the repository, so nothing runs automatically: run `scripts/check.sh` before merging, and run the three scripts above to build a release by hand. The version in `Cargo.toml`, `plugin/plugin.toml` and `plugin/host.luau` must be the same. More: [testing.md](docs/testing.md), [install.md](docs/install.md#building-a-release).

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
