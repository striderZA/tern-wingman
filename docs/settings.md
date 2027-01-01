# Settings and automation

```
tern-wingman show [<id>] [--repo NAME]        every setting and where its value comes from
tern-wingman set <name> <value> [--repo NAME | --task ID | --automation NAME | --main-coordinator | --project-coordinator REPO]
tern-wingman unset <name> [same scopes]
tern-wingman models omp                       the model names omp takes
```

`Ctrl+E` on the board opens the selected task's settings. In Tern, `Ctrl+Alt+E` (command palette: **Open Wingman settings**) opens the settings file itself in Tern's built-in editor; set `board.editor` to a command line (`code`, `zed`, `nvim`) to use another editor. A work setting is looked up task → your entry for the repo → your own → the repo's `.tern-wingman.json` → built in; board settings are yours only. Your settings live in `~/.tern-wingman/settings/config.json`. The full list with explanations is `tern-wingman show`.

## The ones you will change first

| Setting | Default | Meaning |
|---|---|---|
| `check.command` | `none` | the test command; work only counts as done when it passes |
| `check.timeout` | `15m` | how long it may run |
| `worker.agent` / `reviewer.agent` / `coordinator.agent` | `omp` | program, with an optional model: `omp/<model>` (`coordinator.agent none`: no Coordinator) |
| `worker.access` / `reviewer.access` / `coordinator.access` | `full` | `full`: omp `--auto-approve`. `ask`: `--approval-mode always-ask`. `auto` is refused: omp has no auto mode |
| `worker.effort` etc. | `default` | omp `--thinking` level |
| `worker.preset` | `none` | `superpowers`: the worker plans and executes with the Superpowers skills |
| `worker.crashRecovery` | off | Windows only, with a Tern window open: restart an omp worker whose pane exited mid-turn once, closing the dead block and opening a fresh tab in the same worktree while resuming the same session. An omp reviewer that exits before its verdict is reconciled with the review's verdict file first (a verdict written or arriving within the settle window is used without rerunning the review), then one confirmed crash resumes the same reviewer session once and the board's cut-off continuation continues its unfinished turn once when its side effect is not unknown; when the cut-off turn was aborted or left a tool call in flight, the task is left visibly for manual resume instead of repeating a possibly side-effecting tool, and a second confirmed crash fails the review. Off by default; unverified platforms, missing evidence and no window stay manual. The reviewer verdict boundary is verified live in Tern on Windows; the worker restart path is not yet verified live end to end |
| `review.when` / `review.rounds` | `repos` / `3` | what gets reviewed; automatic fix rounds |
| `merge.by` | `you` | `itself` merges once review and checks pass |
| `merge.method` | `squash` | `squash`, `merge` or `rebase` |
| `merge.pr` | on | open a pull request |
| `merge.checks` | `github` | wait for GitHub's checks before merging |
| `merge.sync` | `always` | when main is merged into the branch (`approve`: only before review and after your yes) |
| `workspace.from` | `main` | where worktrees start (`main`, `here` or a branch) |
| `workspace.branch` | `tw/{n}-{slug}` | branch name pattern |
| `workspace.setup`, `.include`, `.teardown` | `none` | per-worktree commands and files |
| `workspace.cleanup` | on | remove a done task's worktree and branch |
| `plan.approve` | `none` | `you` or `reviewer`: a plan first |
| `attempts.by` / `attempts.pick` | `1` / `you` | several attempts at once; who picks |
| `limit.time` / `limit.tokens` | `none` | stop an agent at a limit |
| `repo.cli` | `gh` | `gh` (GitHub) or `bb` (Bitbucket Server) |
| `repo.key` | made from the repo name | short key for ids |
| `board.agents` | `4` | agents at once |
| `board.notify` | `none` | `bell`, or a command run with `TERN_WINGMAN_ID`, `TERN_WINGMAN_TITLE`, `TERN_WINGMAN_EVENT` |
| `board.keys` | `none` | your own chords, as `name=chord` pairs ([names and rules](keys.md)) |
| `board.editor` | `tern` | the editor for **Open Wingman settings**: `tern` (built in) or a command line that gets the file path appended |

### Permissions

The default is full access for all three roles: an agent never waits on a prompt nobody sees, and can do anything you can. The board's rules and the review are guidance, not a sandbox. For more care use `set worker.access ask` (also `reviewer.access`, `coordinator.access`), a plan first (`plan.approve you`) and limits. Your own omp configuration and hooks are untouched; the board adds only flags and a turn-end extension to its own launches.

## Automations

An automation adds a task, and puts an agent on it, on a schedule or when something happens on the board.

```
tern-wingman automations help
tern-wingman automations add|show|change|on|off|run|firings|remove …
```

`Ctrl+S` on an automation's row fires it now. Triggers and conditions are in `crates/flow/src/automations/`.
