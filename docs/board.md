# The board and the Coordinator

The board is a Tern block drawn by `tern-wingman serve`, which the plugin runs. The keys and groups below are those of the current build (`crates/flow/src/board/keys.rs`); `?` on the board shows the same list, with any chords you remapped.

## Tern shortcuts

The plugin adds three commands to Tern itself, in the command palette and on these chords (they work from any pane, not only in the board):

| Chord | Command | Does |
|---|---|---|
| `Ctrl+Alt+W` | Open Wingman board | opens the board beside the focused pane, half and half, in that pane's folder |
| `Ctrl+Alt+A` | Approve the task of the focused agent | asks first, as `Ctrl+L` does, then approves the task whose agent tab is focused (not a one-key merge); "Focus a task's agent first" otherwise |
| `Ctrl+Alt+K` | Go to the Wingman Coordinator | goes to the Coordinator's tab, starting it first when it is not running |

`Ctrl+Alt+W` and `Ctrl+Alt+K` were checked on a real Tern; `Ctrl+Alt+A` was not run live. Tern's own presets bind some other chords (for example `Ctrl+Alt+C`), which is why these are used.

## The repo sidebar

The window half mounts a read-only sidebar in Tern's sidebar slot (`sidebar.panel`). It lists the board's live tasks as repo → task → worker and reviewer, from the same tasks as the board. Each task carries its Wingman status (working, needs approval, ready for review, failed review, review round), on a line of its own. Each worker or reviewer row is followed by its omp state (`omp working`, `omp waiting`, `omp idle`) on a line of its own: Tern's live state, kept apart from the Wingman status. A worker or reviewer whose tab is open is a row you click to focus its pane. A row whose tab is not open yet is plain, and its omp line says there is no live state. The sidebar only focuses; it never opens, moves, renames or closes a session, a tab or a worktree.

It shows only with Tern's vertical tabs on (`"tabs": "Vertical"` in Tern's settings). With the default horizontal tabs, the sidebar slot is not shown and nothing mounts, so the panel is not visible at all; Wingman does not turn the setting on for you. Once shown, it stays on screen across tab switches (a window mount, not a pane).

The sidebar does not need the board open: with no board, serve reads this home's tasks itself on each tick, so it keeps listing them after the board closes.

Data path: serve projects the tasks (`crates/board/src/view/sidebar.rs`) and pushes the projection to the host half when it changes (`{"t":"sidebar"}`); the host keeps it with a rev that carries a value unique to its run; the window half asks for it on its 2-second beat with the rev it has and gets the data only when the rev moved. The window half has no inbound push from the host (its only inbound path is the layout and show links), so it asks; a push would mean a link carrying the whole tree. A live omp state is given only for an open tab while the window half is there: it beats every 2 seconds, and a beat more than 10 seconds old means no state is shown, never a guessed one. Tern's state changes are pushed to the sidebar at once; the window's beat is not.

## The list

Rows are grouped by status: **needs you**, **ready to approve**, **working**, **to do**, **done**. `Alt+S` regroups by repo. The filter row (`Tab` / `Shift+Tab`) is All · Needs you · Working · Ready · To do · Done · Automations · Pinned, each with a count. A row's mark: `◐` an agent works, `◑` its reviewer works, `◇` the board's own step, `◷` queued, `◆` ready to approve, `✓` done, `○` to do, `?` asks you, `!` asks for your OK, `@` needs a login, `✗` went wrong.

At most `board.agents` agents (default 4) work at once; the rest queue.

## Keys

| Key | Does |
|---|---|
| `↑` `↓` `←` `→` | move; `←` `→` fold headings |
| `Tab` / `Shift+Tab` | next / previous filter |
| `Enter` | send what you typed (Coordinator makes tasks); else fold a heading |
| `Shift+Enter` | new line in the text box |
| `Space` | talk to the selected row's agent; again, back to the Coordinator |
| `Esc` | back one step |
| `?` | the key menu |
| `y` / `n` | answer a question the board asks |
| `Ctrl+L` | yes: approve a merge, keep an attempt, retry, take work as it is |
| `Ctrl+R` | send what went wrong back to the task's agent |
| `Ctrl+S` | put an agent on the task (fires an automation on its row) |
| `Ctrl+X` | stop the agent (on a task with none: asks to remove it) |
| `Ctrl+A` | archive or restore |
| `Ctrl+P` | pin or unpin |
| `Ctrl+D` | open its report in Tern (an HTML page in a browser block, anything else in a file block), or its pull request in the browser; where Tern cannot show it, copies its link and says why |
| `Ctrl+E` | the task's settings, full screen |
| `Ctrl+F` | find |
| `Ctrl+Z` | undo |
| `Ctrl+C` twice | close the board; a draft is kept |
| `Alt+O` | go into the row's agent tab |
| `Alt+P` / `Alt+T` | side panel / whole task |
| `Alt+A` | the archive |
| `Alt+C`, `Alt+K`, `Alt+J` | the chat's latest message; scroll it |
| `Alt+D` | show or hide done tasks |

Ctrl does something; Alt only shows or hides. Move a key with the `board.keys` setting, written as `name=chord` pairs; the names, the rules and which keys cannot be moved are in [keys.md](keys.md).

## The Coordinator

The Coordinator is an omp agent behind the text box (`coordinator.agent`, default `omp`; `none` turns it off). Say what you want; it adds tasks and, when you ask, starts them. A project can have its own coordinator: `Space` on a repo's heading talks to it and `Alt+O` goes into its tab (the board has no Coordinators filter and no key on a heading to start or stop one). `Ctrl+Alt+K` goes to the main Coordinator from anywhere in Tern. From a shell:

```
tern-wingman coordinator                       # who it is, how it stands
tern-wingman coordinator tell "split the login work in two"
tern-wingman coordinator open                  # into its agent tab
tern-wingman coordinator restart | new | stop
tern-wingman coordinator --project REPO tell "…"
```

## Task commands

Everything on the board has a command. `tern-wingman help` lists them all; the ones you use most:

| Command | Does |
|---|---|
| `add <title> [--desc T] [--repo R] [--delegate]` | add a task, optionally start it |
| `delegate <id> [--after ID] [--now]` | put an agent on it, or have it wait for others |
| `tell <id> <text>` | message the task's agent |
| `approve <id> [--anyway]` | merge finished work; approve a plan |
| `review` / `retry` / `fix <id>` | send findings, the saved error, or failure details back |
| `finish <id>` | finish anyway |
| `stop`, `archive`, `restore`, `pin <id>` | as the keys |
| `details <id>` | failure details, review, limits used |
| `show [<id>]`, `set`, `unset` | settings ([settings.md](settings.md)) |

An id is `repo/134`; a repo's short key works too (`TW-134`, any case; `repo.key` sets it).
