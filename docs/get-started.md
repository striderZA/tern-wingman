# Getting started

From nothing to a merged task. About ten minutes.

## You need

- **Tern 1.0.1 or newer.** `tern --version` says which. Older Terns lack what the plugin's window half needs.
- **omp**, on your `PATH` and signed in to its provider. Tern Wingman starts no other agent program.
- **git**, and a repository with an `origin` remote (without one nothing is pushed and no pull request is opened).
- **`gh`, signed in,** for pull requests on GitHub and for `tern-wingman update`. A Bitbucket Server repo uses `bb` instead (`repo.cli bb`).
- Windows x64 or Linux x64. On Windows also Git for Windows (a repo's set-up and check commands run through `sh`) and PowerShell 7 (`pwsh`) for the install script.

## 1. Install

Install the newest release with one command:

```sh
curl -fsSL https://github.com/striderZA/tern-wingman/releases/latest/download/install.sh | sh
```

```powershell
pwsh -ExecutionPolicy ByPass -c "irm https://github.com/striderZA/tern-wingman/releases/latest/download/install.ps1 | iex"
```

Or download the archive for your platform from the [releases](https://github.com/striderZA/tern-wingman/releases) (`tern-wingman-<version>-windows-x64.zip` or `…-linux-x64.tar.gz`), unpack it and, from the unpacked folder, run `tern-wingman install`. Then:

```
tern-wingman doctor        # checks Tern, the plugin, omp, the home folder; changes nothing
```

`install` keeps the program in `~/.tern-wingman/bin/<version>/`, links the plugin in Tern and writes a how-to skill for omp's agents. [install.md](install.md) lists exactly what it touches. Put the program's folder on your `PATH` (or call it by path) to use the other `tern-wingman` commands below. Then `tern-wingman doctor` checks Tern, the plugin, omp and the home folder, and changes nothing.

## 2. Open the board

In a Tern window whose tab is in your repository, Press `Ctrl+Alt+W`, or pick "Open Wingman board" from the command palette. The board opens beside the focused pane, in that pane's folder, and takes focus. If a board is already open, the command focuses it instead of adding another. The block draws the board. Each board block has its own state, so two boards can sit beside two repos.

If the block shows nothing, see [troubleshooting](troubleshooting.md).

## 3. Add a task

Type what you want in the box at the bottom and press `Enter`. The Coordinator (an omp agent) turns your words into one task or several. `Ctrl+S` puts an agent on the task you selected. With no Coordinator on this machine, `Ctrl+S` adds what you typed as a task and starts an agent on it at once.

From a shell, the same:

```
cd path/to/your/repo
tern-wingman add "Add a greeting to the README" --delegate
tern-wingman list
```

The task gets a worktree and a branch (`tw/<n>-<slug>`) under `~/.tern-wingman`, and an omp agent in its own Tern tab. `Alt+O` on its row takes you into that tab.

## 4. Review and approve

When the agent finishes, the board commits, merges main in, runs your check (if `check.command` is set), opens a draft pull request (only when there is an `origin` and `merge.pr` is on) and has a reviewer agent look at it. The task moves to `ready to approve`. Select it and press `Ctrl+L`: the board asks first, then merges. [How work gets done](how-work-gets-done.md) has the whole path and what happens when a step fails.

## Ask an agent to set it up

The Coordinator is a full omp agent and the board's commands are in its rules, so the rest of the setup can be described in words. Type it in the board's text box, or from a shell:

```sh
tern-wingman coordinator tell "set my-app's check command to npm test and make it show me a plan first"
```

It makes the change and says what it did; `tern-wingman show [--repo NAME]` shows each value and where it comes from.

- **Register a project.** A repo joins the board the first time the board or a command sees it: open the board in its folder (`Ctrl+Alt+W`), or name the folder when asking for a task — *"add a task to update the README in ~/dev/my-app."* Give it a short key too: *"give my-app the key APP"* (`repo.key`).
- **Check command.** *"In my-app the check is `npm test`; set `check.command` so work only counts as done when it passes."* Without one, review alone gates the merge.
- **Models.** *"Review my-app's work with `omp/<model>`"* (`reviewer.agent`); `tern-wingman models omp` lists the exact names. The same works for `worker.agent` and `coordinator.agent`.
- **Worktree preparation.** *"For my-app, copy `.env` into each worktree and run `npm ci` before the agent starts"* (`workspace.include`, `workspace.setup`), and `workspace.teardown` for what runs before a worktree is removed.
- **Plans, limits, attempts.** *"Always show me the plan before anything builds in my-app"* (`plan.approve you`); *"never more than two hours or two million tokens on a task"* (`limit.time`, `limit.tokens`); *"try this one three ways and let me choose"* (`attempts.by 3`, for that task).
- **Merge policy.** *"In my-app, merge by itself once review and checks pass"* (`merge.by itself`), or *"always wait for my yes"* (the default `merge.by you`). *"Run at most two agents at once"* is `board.agents` for the whole board.
- **Schedules and reactions.** *"Every Monday at nine, check my-app's outdated dependencies"* or *"after every merge, update the changelog"* — automations (`automations`), not one-off tasks.
- **Standing notes for the Coordinator.** *"Tell me which setting you changed, in one line"* — `coordinator.instructions`; the next message tells a running Coordinator its rules changed, and a fresh one reads them at start.

Settings are read nearest answer first: the task, your entry for that repo, your own default, the repo's `.tern-wingman.json`, the built-in. Say *"for everything"* to change your default, *"for my-app"* for one repo. [Settings and automation](settings.md) lists the settings.

## Next

- [The board and the Coordinator](board.md): keys, filters, chat.
- [Settings and automation](settings.md): set a check command, a plan first, limits, and the settings above.
- Press `?` on the board for every key.
