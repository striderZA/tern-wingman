# Troubleshooting

Start with:

```
tern-wingman doctor
```

It checks Tern (version, daemon), the plugin package against the program, omp, the home folder and task worktrees, disk space and leftovers. It says what to do for each problem, changes nothing, and exits 1 when it finds one.

| Symptom | Cause and fix |
|---|---|
| The board block is empty, or "no `tern-wingman serve` of this home runs" | The plugin is linked but its program is not running. `tern plugin reload wingman`, then open the board again (`Ctrl+Alt+W`). |
| `doctor` says Tern is too old, or the window half fails | Tern older than 1.0.1 lacks `cx.hosts:send`. Update Tern. |
| `Ctrl+Alt+W` and the palette entry "Open Wingman board" are missing | The plugin is not linked on that host. Run `tern-wingman install` again; add `--window KEY` for the window whose daemon should take it. |
| Windows: install worked but the window does not see it | Tern keeps one daemon for normal and one for elevated processes. Run `install` from a shell of the same elevation as the Tern window. |
| A message to the Coordinator "waits in the queue" | No board is running to deliver it. Open the board block; see the first row. |
| `doctor`: "No sh is found" (Windows) | Install Git for Windows, or put its `bin` on `PATH`; repo set-up and check commands run through `sh`. |
| `add --repo PATH` says "No repo or folder" for a `/c/…` path | Git Bash turns `/c/…` into `C:/…` itself, so this happens only when that conversion is off (`MSYS_NO_PATHCONV=1`) or in a bash that is not Git Bash. Give the Windows form (`C:\…`, quoted), or `cd` into the repo and run `add` without `--repo`. |
| A retry says `already exists` for a `tw/…` worktree (an older build) | Remove that task's worktree (`git worktree remove --force <dir>`) and delete its `tw/…` branch, then delegate again. |
| Tasks start no agent | `board.agents` (default 4) are busy, or the task waits `--after` others. `tern-wingman details <id>`. |
| An agent asks for approvals nobody sees | `worker.access ask` is set. Set it back to `full`, or answer in the task's tab (`Alt+O`). |
| A task is stuck on "Finishing" | `Ctrl+L` or `finish <id>` takes it as it is. |
| A pull request is not opened | No `origin`, `gh` not signed in (or `repo.cli` wrong), or `merge.pr` off. |
| Disk fills up | `tern-wingman sweep --dry`, then `sweep`: temporary files, leftovers of ended tasks. |
| `update` failed | The previous version is installed again and the command says so. The archive is checked against `SHA256SUMS`; use `--archive FILE --sha256 HEX` offline. |
| `uninstall` left a file (Windows) | The running program cannot delete itself; delete it by hand. |
| A command refuses a home inside `.herdr-wingman` | By design: Tern Wingman never uses herdr-wingman's folders. Unset `TERN_WINGMAN_HOME` or point it elsewhere. |

Linux: the release builds and the check passes, but linking and running against a real Tern there is not verified yet; report what you see. [Checked on Tern](../checked-on-tern.md) records what was observed.
