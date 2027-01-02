# The board and the Coordinator

The board is a Tern block drawn by `tern-wingman serve`, which the plugin runs. The keys and groups below are those of the current build (`crates/flow/src/board/keys.rs`); `?` on the board shows the same list, with any chords you remapped.

## Tern shortcuts

The plugin adds nine commands to Tern itself, in the command palette and on these chords (they work from any pane, not only in the board):

| Chord | Command | Does |
|---|---|---|
| `Ctrl+Alt+W` | Open Wingman board | opens the board beside the focused pane, half and half, in that pane's folder; if a board is already open, focuses it instead of opening another |
| `Ctrl+Alt+E` | Open Wingman settings | opens `~/.tern-wingman/settings/config.json` in Tern's built-in editor (creating it first if needed); `board.editor` picks another editor command |
| `Ctrl+Alt+A` | Approve the task of the focused agent | asks first, as `Ctrl+L` does, then approves the task whose agent tab is focused (not a one-key merge); "Focus a task's agent first" otherwise |
| `Ctrl+Alt+K` | Go to the Wingman Coordinator | goes to the Coordinator's tab, starting it first when it is not running |
| `Ctrl+Alt+N` | Go to the next task that needs you | moves the sidebar cursor to the most urgent task that needs you (a failed review or merge, then what waits for your yes, then a waiting agent) and focuses its agent's pane; again for the next one |
| `Ctrl+Alt+M` | Next row in the Wingman sidebar | moves the sidebar's cursor down one row (repo, task, or agent) |
| `Ctrl+Alt+H` | Previous row in the Wingman sidebar | moves the cursor up one row |
| `Ctrl+Alt+O` | Fold or unfold the Wingman sidebar's repo | folds or unfolds the cursor's repo (on a task or agent, folds its repo) |
| `Ctrl+Alt+I` | Open the Wingman sidebar's row | focuses the pane of the row under the cursor (an agent, or a task's agent) |

`Ctrl+Alt+W`, `Ctrl+Alt+K` and `Ctrl+Alt+N` were checked on a real Tern (N with a bound pane). In an isolated Tern window, the five sidebar chords were pressed through the harness's key input as `Meta+Alt+<key>`: `M` moved the cursor and focus, `H` moved it back, `O` folded a repo (its heading text changed to `▸`), `I` focused the cursor row's pane, and `N` focused the bound pane of the top task. `Ctrl+Alt+<key>` sent to the harness does nothing. Real OS key presses could not be sent from the test session (no foreground window), so a physical keyboard was not used. `Ctrl+Alt+A` was not run live. Tern's own presets bind some other chords (for example `Ctrl+Alt+C`), which is why these are used.

## The repo sidebar

The window half mounts a read-only sidebar in Tern's sidebar slot (`sidebar.panel`). It lists the board's live tasks as repo → task → worker and reviewer, from the same tasks as the board. Each task carries its Wingman status (working, needs approval, ready for review, failed review, review round), on a line of its own. Each worker or reviewer row is followed by its omp state (`omp working`, `omp waiting`, `omp idle`) on a line of its own: Tern's live state, kept apart from the Wingman status. A worker or reviewer whose tab is open is a row you click to focus its pane. A task row you click focuses its agent's pane (the one `Ctrl+Alt+N` would focus), and a repo row folds or unfolds. A row whose tab is not open yet is plain, and its omp line says there is no live state; a click on such a row, or on a task with no open tab, shows a toast saying the tab is not open yet (or closed), so no click does nothing. The sidebar only focuses; it never opens, moves, renames or closes a session, a tab or a worktree.

It shows only with Tern's vertical tabs on, and Tern's sidebar shown. A sidebar command (or its chord) brings it up first when Tern's tabs are on top or its Show/hide sidebar has hidden the column: it switches Tern to vertical tabs and shows the sidebar, then moves, folds or focuses. The same workspace and agent list is also a standalone native block, the **Wingman panel** (`wingman.panel`). Open it with the **Wingman** widget in the widget bar (place it from Edit widgets) or the palette command **Open the Wingman panel**: it opens beside the focused pane, and a repeat open focuses the panel that is already open rather than adding another. It does not depend on the sidebar being shown, and it never changes the tab orientation or toggles the sidebar. A task or agent row in the panel focuses that agent's pane (the same as the sidebar row), and says so in a toast when the agent's tab is not open or closed.

Keys. Five global commands drive the sidebar from anywhere (palette, or their chords): `Ctrl+Alt+M` next row, `Ctrl+Alt+H` previous row, `Ctrl+Alt+O` fold or unfold the cursor's repo, `Ctrl+Alt+I` open the cursor's row (focus its agent's pane), and `Ctrl+Alt+N` go to the next task that needs you (focus its pane). Each command also brings the sidebar up when Tern's tabs are on top or the sidebar is hidden (it switches to vertical tabs and shows the sidebar), so the hotkey never moves a cursor you cannot see. The cursor moves through the same rows the sidebar shows; a repo folded by a command stays folded while the window is open. Focus can enter the sidebar: Tab from Tern's "Filter tabs" field lands on its rows, and the row that takes the focus becomes the cursor. So the sidebar's own keys (`↑` `↓` move, `←` `→` fold or unfold, `Enter` open or fold, `n` the next task that needs you) act on the focused row, the same row a click on it acts on. While focus is in the sidebar, a cursor move from a chord moves the focus to the new row too; from a pane, the chord moves the cursor and leaves the focus in the pane. The chords were checked against Tern's defaults (no preset conflict is logged).

Tab marks. The tab of each worker and reviewer the board opened through the window (named by the window when the tab opened) carries its task's board mark before its name, for example `◐ Agent A (omp)`, and the mark follows the task's state (`◐` working, `✓` done, `◆` ready to approve, `✗` went wrong, and the others of the row marks above). A restart in the same tab keeps the mark. The mark is set when the state changes and never stacks: the name is the board's own, not read back from Tern. An archived task's tabs keep their name without a mark. A tab opened before this change, or through the Tern command line (which names no tab), has no mark; it gets one when a new tab is opened for its agent. Other tabs are not touched.

Attention order. The projection gives each task an `attention` number: twice its Wingman rank (a failed review or a went-wrong merge is 4; ready for review, needs approval, behind main, a plan or a pick, or a reviewer that needs you is 3; anything else is 0), plus one when an open worker or reviewer waits for input. The jump goes to the highest number first, in the sidebar's order on a tie, and a task with 0 is never a jump. `focus` is the pane a jump focuses: the agent that waits on you first, else the first open agent; a task with no open tab has none, and the jump says so.

The sidebar does not need the board open: with no board, serve reads this home's tasks itself on each tick, so it keeps listing them after the board closes.

Notifications. Wingman is the one notifier. The sidebar sends none: mounting it, refreshing it and marking tabs only read the tasks, and a task that newly needs you, is ready to approve or failed still sends its one `board.notify` notice or command (`settings.md`). Caveat: the third-party `workspaces-sidebar` plugin posts its own OS notification for every agent that waits for input, and its source shows no setting to turn that off. Wingman does not install, require or change it. Duplicates happen only when `board.notify` runs a command that posts a desktop notification. `bell` is an in-Tern toast on the board's block, not an OS notification, and the default `none` sends nothing; so with those, `workspaces-sidebar` is the only OS notifier. To keep only Wingman's OS notices, remove that plugin.

Data path: serve projects the tasks (`crates/board/src/view/sidebar.rs`) and pushes the projection to the host half when it changes (`{"t":"sidebar"}`); the host keeps it with a rev that carries a value unique to its run; the window half asks for it on its 2-second beat with the rev it has and gets the data only when the rev moved. The window half has no inbound push from the host (its only inbound path is the layout and show links), so it asks; a push would mean a link carrying the whole tree. A live omp state is given only for an open tab while the window half is there: it beats every 2 seconds, and a beat more than 10 seconds old means no state is shown, never a guessed one. Tern's state changes are pushed to the sidebar at once; the window's beat is not.

## The list

Rows are grouped by status: **needs you**, **ready to approve**, **working**, **to do**, **done**. `Alt+S` regroups by repo. The filter row (`Tab` / `Shift+Tab`) is All · Needs you · Working · Ready · To do · Done · Automations · Pinned, each with a count. A row's mark: `◐` an agent works, `◑` its reviewer works, `◇` the board's own step, `◷` queued, `◆` ready to approve, `✓` done, `○` to do, `?` asks you, `!` asks for your OK, `@` needs a login, `✗` went wrong.

At most `board.agents` agents (default 4) work at once; the rest queue.

Right-click a task row for its context menu, which also lists the row's other actions. The menu acts on the row it was opened on. **Queue it** puts an agent on a task that is waiting to start, the same as `Ctrl+S`: it starts now, or queues behind the running agents when the `board.agents` slots are full. **Cancel it** cancels a queued task from the queue or stops a running task's agent, the same as `Ctrl+X`. Choosing an entry selects that row and then does what its key does; a click elsewhere or `Esc` closes the menu. Tern 1.0.8 gives the board no event when a row's menu opens, so the selection highlight moves to the row only when an entry is chosen (closing the menu without choosing leaves the selection unchanged).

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
