# The board and the Coordinator

The board is a Tern block drawn by `tern-wingman serve`, which the plugin runs. The keys and groups below are those of the current build (`crates/flow/src/board/keys.rs`); `?` on the board shows the same list, with any chords you remapped.

## Tern shortcuts

The plugin adds three commands to Tern itself, in the command palette and on these chords (they work from any pane, not only in the board):

| Chord | Command | Does |
|---|---|---|
| `Ctrl+Alt+W` | Open Wingman board | opens the board beside the focused pane, half and half, in that pane's folder |
| `Ctrl+Alt+A` | Approve the task of the focused agent | approves the task whose agent tab is focused (it asks first, as `Ctrl+L` does); "Focus a task's agent first" otherwise |
| `Ctrl+Alt+K` | Go to the Wingman Coordinator | goes to the Coordinator's tab, starting it first when it is not running |

`Ctrl+Alt+W` and `Ctrl+Alt+K` were checked on a real Tern; `Ctrl+Alt+A` was not run live. Tern's own presets bind some other chords (for example `Ctrl+Alt+C`), which is why these are used.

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
| `Ctrl+D` | open its report or pull request in the browser |
| `Ctrl+E` | the task's settings, full screen |
| `Ctrl+F` | find |
| `Ctrl+Z` | undo |
| `Ctrl+C` twice | close the board; a draft is kept |
| `Alt+O` | go into the row's agent tab |
| `Alt+P` / `Alt+T` | side panel / whole task |
| `Alt+A` | the archive |
| `Alt+C`, `Alt+K`, `Alt+J` | the chat's latest message; scroll it |
| `Alt+D` | show or hide done tasks |

Ctrl does something; Alt only shows or hides. Move a key with the `board.keys` setting, written as `name=chord` pairs separated by commas, for example:

```
tern-wingman set board.keys "chatMessage=ctrl+g, menu=f1"
```

A chord is a key (a letter, `f1` to `f12`, `up`, `enter`, `space`, …) after `ctrl`, `alt` or `shift`, joined by `+`. The names are: `up` `down` `fold` `unfold` `pageUp` `pageDown` `filter` `enter` `talk` `back` `menu` `sayYes` `sayNo` `yes` (Ctrl+L) `sendBack` (Ctrl+R) `nextAttempt` `delegate` `stop` `archive` `pin` `openLink` `settings` `putBack` `undo` `find` `free` `close` `chatMessage` `chatScrollUp` `chatScrollDown` `side` `panel` `archiveView` `byRepo` `allDone` `open`. `none` takes your chords back to the defaults. `set` accepts any name; a name that is not in this list has no effect.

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
