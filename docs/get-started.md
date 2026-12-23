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

`install` keeps the program in `~/.tern-wingman/bin/<version>/`, links the plugin in Tern and writes a how-to skill for omp's agents. [install.md](install.md) lists exactly what it touches. Put the program's folder on your `PATH` (or call it by path) to use the other `tern-wingman` commands below.

## 2. Open the board

In a Tern window whose tab is in your repository, Press `Ctrl+Alt+W`, or pick "Open Wingman board" from the command palette. The board opens beside the focused pane, in that pane's folder, and takes focus. The block draws the board. Each board block has its own state, so two boards can sit beside two repos.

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

## Next

- [The board and the Coordinator](board.md): keys, filters, chat.
- [Settings and automation](settings.md): set a check command, a plan first, limits.
- Press `?` on the board for every key.
