# Checked on Tern

What was observed on a real Tern build for each native interaction the Wingman board depends on (HW-1 revision 3, §9 step 1). Spike code is not in this repository; it lives in the task's scratch folder and was not landed. Evidence (logs, screenshots, the omp session files, the live process trees, the clipboard scripts) is in `C:\Users\u086578\.herdr-wingman\reports\tern-wingman\1\evidence\`.

Status: **verified** = observed in a logged run and saved in the evidence folder; **partial** = part of the interaction observed; **not verified** = not observed, with the attempts made.

## Environment

- Tern under test: **1.0.1**, source tag `v1.0.1` (commit `5803524438263d8d76024bfbcf373c4b27eaf4f1`), exported with `git archive`, built as an isolated release binary (`cargo build --release --locked -p tern`, 2899 s). It self-reports `tern 0.1.0 · Development build` because the export has no release metadata; the tag is the version of record.
- Installed Tern (`0.9.60`, commit `ce4a63c`) and the user's daemons (`tern-u086578` pid 8280, `tern-u086578-admin` pid 25932) were not modified or stopped.
- Platform: Windows 11 (win32 10.0.26100), x64, RDP session 2. The harness window is 1280×800.
- omp: 19.7.1, model Haiku 5.5 (1M).
- Isolation: the editor runs used a third root, `WNG-1\state3` (daemon socket `\\.\pipe\wng3-spike`, harness port 47395), started with `--control 47395` from a clean saved state. Its screenshots went to the repo worktree's `target/shots` by harness default; they were moved to the evidence folder and the worktree `target/` removed. The scratch roots are `WNG-1\state` (the runs for items 1–4, 6–8, 10, 11, with daemon socket `\\.\pipe\wng1-spike`) and `WNG-1\state2` (the final editor and clipboard runs, socket `\\.\pipe\wng2-spike`, harness port 47392). Each root has its own `TERN_CONFIG_DIR`, `TERN_BLOB_DIR` and `STENCIL_LOG_DIR`, set explicitly on every call. `TERN_PANE`, `TERN_PANE_SOCKET` and `TERN_IDENTITY` were unset.
- omp isolation: the wrapper passes `--session-dir` to a scratch folder, so scratch sessions do not land in `~/.omp/agent/sessions`. omp still reads its config and credentials from the user's home. Earlier runs wrote session directories under the real `~/.omp/agent/sessions` (names containing `-tmp-hp-0-1784bd-WNG-1-…`); those were removed, and the removal is the only change made to the user's omp home.
- Clipboard: the user's clipboard held text (`https://github.com/striderZA/tern-wingman`). Tests set an image on the clipboard and restored the text afterwards (`clip-set.ps1`, `clip-restore.ps1`).

## Results

| # | Interaction | Status | Observed outcome |
|---|---|---|---|
| 1 | Table row click (`select`) | **verified** | `click 700 112` → `ev=select item=r2 id=main.0`; the row drew selected (`selected=r2` in the block). |
| 2 | Table row menu (`action`) | **partial** | Right-click opened Open / Delete / Copy. `click` on Open → `ev=action act=open item=r2`. Delete and Copy not clicked. |
| 3 | Action button (`action`) | **verified** | Ping → `ev=action act=ping`. Prompt pane → `ev=action act=prompt`. Buttons send their event through `actions = { click = "…" }`; the `act` prop on a button does not fire. |
| 4 | Dock editor focus | **verified** | Clicking the editor (by coordinates, and by selector `[role=textbox]`) logs `ev=focus id=dock.0.draft`. Repeated across runs 2, 3, 8 and state2. |
| 4b | Dock editor caret | **verified** | Fresh root `state4` (port 47396, socket `wng4-spike`): the editor reads `sf sf-editor empty` before any input and `sf sf-editor focused` after the click. The spike answers `ev=focus` with `cx:frame({{"focus", ev.id}})` (state3 run 1 log: `frame focus id=dock.0.draft`). `evidence/editor-state4-wng44.png` shows the caret after the typed text with the accent ring. The harness `stats caret:true` is still the generic `animating` flag, so the editor caret rests on `.focused` and the screenshot. `focused_element` reads `textarea.tv-input` throughout. |
| 5a | Typing into the dock editor | **verified** | Two runs, attributed separately. (1) state3 run 1, log lines: `key name=h text=h` and `key name=i text=i` with the focus answer and `key` handler in place (`spike-host-focus-keys.luau`). (2) Fresh state4, DOM and screenshot only: `click [role=textbox]` then `type wng44` leaves the editor at `text="wng44"` (the view renders `state.draft`, so the key handler ran; `evidence/editor-state4-wng44.png`). The state4 `probe.log` stayed empty: the host's PowerShell log append failed with a file lock in state3, and the state4 log was not written, so the state4 keys are not in a log. Earlier failed attempts (no focus answer, `tern send`, DOM focus without the handler) are not re-run. |
| 5b | Image paste into the dock editor | **not verified** | Retry on fresh `state4` with the documented combo `key Ctrl+v`: the harness accepted it (no error), the editor stayed `wng44`, and no `img` or attachment element appeared in `.sf-editor`. The state4 block log is unavailable, so whether the block received a paste event is unknown; the result is "no visible paste", not a paste failure. An earlier attempt sent `key ctrl+v`, which the harness delivered as plain `v` with `ctrl=false`. `harness.md` documents no clipboard command. The user's clipboard was restored to its text afterwards. |
| 6 | `agent_state` window event | **verified** | `old=nil new=idle` on start; `idle → working → idle` for a turn sent with `tern send <pane> text …` + `keys Enter` (run 5). The prompt-button turn in run 6 logged `agent_finished` only; its `working` transition was not logged. |
| 7 | `agent_finished` window event | **verified** | `agent_finished pane=4294967298 result=done` for both turns. |
| 8 | Prompting the omp composer via `tern.pane.write` | **verified** | The Prompt pane button wrote `wingman probe: reply with the word ok`, then `\r`, into the restored omp pane. omp replied `ok`. The session file gained that user message (two user messages total, no replay). |
| 9 | `cx.agents:ask` into the omp composer | **not verified** | Not run; `pane.write` was used. |
| 10 | `reopen` filter for omp launched through the exec wrapper | **verified for the `ev.command` case; `ev.line` case not tested** | The wrapper is launched with no arguments (`tern new tab -- wingman-exec.cmd`); its body is `omp --session-dir "<scratch>" %*`. After a daemon stop and restart with state kept, the reopen handler logged `reopen command=…\wingman-exec.cmd line=nil how=resume agent=omp`. The handler matches `ev.command` and returns `wingman-exec-marked.cmd`, which logs a marker line to `reopen-marker.log` and then runs the same omp. The live process tree (`process-tree-filter.txt`) shows daemon → `pwsh` → `cmd /c wingman-exec-marked.cmd --resume …` → `omp --session-dir … --resume …` → supervised omp. The restored session had one user message: no prompt replay. Not tested: the `ev.line` case (a wrapper typed at a shell prompt, where `ev.line` is set and Tern appends `--restore FILE`). |
| 11 | Timer-originated `wingman://` layout link | **verified** | A host timer called `BlockCx:open("wingman://probe-layout")`. The window's `tern.route.link` handler returned `{ block = "wingman-probe.inert" }`, and an inert block opened (`tern ls` lists `wingman-probe.inert`). Both the route delivery and the layout effect were observed. |

## Corrections to the earlier version of this document

- The earlier wrapper was `wingman-exec.cmd omp`, which put `omp` into `ev.command`. Tern appended `--resume`, so the restored omp ran `omp omp --resume …`, and the first prompt was sent again as a new turn. The wrapper is now launched with no arguments, and no prompt replay was seen.
- Restored probe blocks re-run their timers. Each daemon restart replays every saved block, so timers and `pane.write` run once per block. Restored blocks keep their original args, so the spike's `primary` gate does not stop the link timer on restore. Prompt delivery is therefore button-driven. A real board must dedupe per block.
- A `route.link` that opens a block with its own timer cascades (one new block every 4 s). The spike first did that and was stopped; the link now opens an inert block with no timer.
- `tern.on("route.link")` is not a window event. The hook is `tern.route.link(fn)`.
- A CLI run inside a Tern pane binds to the user's daemon through `TERN_PANE_SOCKET`. `tern ctl` ignored the scratch socket and read the user's daemon once (read-only help).
- A button's `act` prop does not fire; buttons need `actions.click`.
- Earlier versions of this document recorded editor typing and image paste as "manual, needs a person", and recorded editor typing as failing. The typing failure was a spike fault (no focus answer, no key handler). Typing is verified now (5a); image paste is still not verified (5b).

## The omp agent adapter (HW-1 §9 step 3)

Checked on omp 19.7.1, Windows 11, with a real omp in print mode and a scratch `--session-dir`; nothing under the user's omp config was written.

- `-e <file>` loads a one-file extension of the launch's own; `agent_end` ran the report command once, with `{ session_id, transcript_path }` on stdin, and `transcript_path` was the real session file.
- `--session-id <lowercase uuid>` names the session: the file is `<time>_<id>.jsonl`. `--resume <id>` reopens it.
- Session lines: `message` entries with `role` user, assistant or toolResult; an assistant's `stopReason` is `stop`, `length`, `toolUse`, `aborted` (with `errorMessage`) or `error` (with `errorMessage` and `errorStatus`). `custom` lines (also after the last reply), `title`, `model_change` and `thinking_level_change` are not messages.
- `--thinking` lists `off … max, persistent, auto`; `--approval-mode` takes `always-ask`, `always-ask-cached`, `write`, `yolo`; `--auto-approve` is full access. There is no auto mode and no folder trust (nothing in `--help`, the config or the extension API names one).
- The extension driven with fake events (bun): `willContinue` is no end, a repeated end is reported once, an end from another session file is ignored, a retryable provider error is held 3 s and dropped when `agent_start` follows.
- `--no-tools` cannot be combined with `-e`.

## The minimal plugin and serve (HW-1 §9 step 4)

Checked by tests against a fake plugin on the wire (`tests/tern_wire.rs`, `tern_ops.rs`, `tern_ownership.rs`). **No real Tern was run for this step** (step 5 below ran it).

Seen on a real Tern in step 5 (below): the host and window halves load, `serve` is spawned from `binary.txt`, the block shows the view and takes keys, and a task tab opens, is named and is closed. The tab runs the agent's own program (`omp …`); the `exec`, `ev.line` and `launch::argv` design this step assumed was dropped in step 5 (a tab running `tern-wingman exec` is no omp to Tern and is not resumed after a restart).

Missing at the plugin boundary (reported, not worked around): `cx.layout:new_tab` returns a pane, not a tab, so a tab is named through `cx.session:tab_of`; a window half cannot be asked whether a window is attached, so no window is known only by silence (the host answers `no_window` until a window half has spoken; the window half beats every 2 s and the host answers `no_window` after 6 s without one, which is when the CLI is tried; a request that times out with a window believed present is an error, never retried (the tab may have opened)).

## The omp-only proof (HW-1 §9 step 5, §10)

Run on Windows 11 with Tern 1.0.1 (the isolated build of the step 1 spike), omp 19.7.1, the debug build of this branch. Evidence (screenshots of every step, the task record, the scripts that set up and tore down the scratch) is in `C:\Users\u086578\.herdr-wingman\reports\tern-wingman\5\evidence\`; the full account is `report.md` beside it.

Setup: a scratch Tern daemon (`\\.\pipe\wng5-proof`), its own `TERN_CONFIG_DIR`, `STENCIL_LOG_DIR`, `LOCALAPPDATA` and omp agent dir (`PI_CODING_AGENT_DIR`, a copy of the settings and sign-in), its own window with `--control`, a scratch `TERN_WINGMAN_HOME`, a scratch repo with a bare `origin` (`merge.pr off`, `workspace.from develop`, a check command). `TERN_BLOB_DIR` is an output of Tern 1.0.1 (it sets it in every pane), not a setting: the blob cache is under `%LOCALAPPDATA%\Tern`, so the scratch Tern got its own `LOCALAPPDATA`.

| § 10 step | Result |
|---|---|
| 1 Window opens, board opens empty | **verified** (the board command is a no-op until the plugin is Ready: the first run after a fresh start must wait) |
| 2 Add a task, delegate | **verified** with the harness `key Ctrl+s` (Tern's scripted window sends its primary modifier as `meta`; a real keyboard's `ctrl` was not tried); the tab opened in a worktree under the scratch home on `tw/1-…`, the first prompt was taken, the row went to working |
| 3 Finish line | **verified**: commit, check, review by an omp reviewer (it failed the work once, the agent fixed it, it passed), "ready to approve". With `merge.pr off` nothing is pushed before approval |
| 4 Approve, land, clean up | **verified on origin's default branch; accepted by the human as a documented deviation (landing rule unchanged)**: `Ctrl+L`, then `y`; the branch, the worktree and the tab are gone. §10 says `origin/main`. What the carried v1.0.0 rule does (`sync.rs` `pushed_to`, `delegate/from.rs` `named`): `workspace.from main` is the default word, not a named branch, so with `merge.pr off` the task merges into the local checkout's branch, and nothing is pushed (observed in run r9: local `main` moved, `origin/main` stayed at `init`). A task started from a *named* branch lands on that branch at origin by a push, also when it is origin's default branch. Run r10 did that with origin's `HEAD` set to `develop` and `workspace.from develop`: `origin/develop` gained the commit, local `main` and `origin/main` did not move. So the proof lands on origin's default branch (named `develop` there), not on a branch called `main`. |
| 5 Close the board pane during step 3 | **verified**: `serve` and omp kept their pids, the stage went on, the command reopened the board in the same state |
| 6 Close the window, reopen | **verified**: daemon, `serve` and omp untouched, same state in the new window (every window open adds a shell tab: Tern's own behaviour) |
| 7 Stop and start the daemon while omp works | **verified**: the restore and the unchanged relaunch were seen in r8, r9, r11 and r12, and the task finished with no manual input in r9 and r12 (r8 and r11 were stopped for fixes). The daemon and window were killed hard (`Stop-Process -Force`) while omp sat in a `wait` tool call of a 100 s or 150 s `sleep`; in r12 the agent tab was the visible one. Tern restored the tab and ran the pane's own command again, unchanged (`omp … --session-id <same id> …`); omp opened the same session file (a second `session_activation` line, one session file, one task prompt); exactly one `omp` pair (launcher and child) ran. Tern did not call the plugin's `reopen` filter in any of these (no `wingman: reopen` warning in the daemon log, the process has no `--resume`), Tern only calls `reopen` when it holds an omp session handle for the pane (`daemon/server/persist.rs`: `relaunch` with a handle, else `rerun` of the pane's own command), which never happened in r8 to r13. The scoped filter is **kept** for that case (it takes `--session-id` off the board's own panes and leaves one `--resume`; other omp panes untouched), covered only by a Luau check of the rewrite (`evidence/reopen-filter-test.txt`), live trigger not reproduced since r7. Final binary (`tern-wingman-11`) restarted in r13: one continue, task reached review unaided. 20 s after the restored agent was at rest, with no turn-end event waiting and the conversation ending in a session activation after the last message (`finish/cut_off.rs`), the board sent one "continue" (`cutoffSentAt`; one user message after the second activation); the agent finished, the finish line ran and the task reached review and approval with nobody typing. A first version continued on "idle and unfinished" alone and sent the words every 20 s to a live agent that waited on its own job (r8): fixed by the activation gate, with unit tests. **Not seen since r7:** a restore where Tern has an omp session handle and adds `--resume`; the kept filter is meant for it. |
| 8 Isolation | **verified for the final run only**; earlier runs leaked (see the report) |

**Verdict: all §10 cases ran on a real Tern 1.0.1; three things stay open for the human to judge before parity work.** Cases 1-3, 5-8 hold (board, delegate with real omp edits, finish line with check and omp review, board pane closed, window closed and reopened, hard daemon restart with exactly one resumed agent that the board continued on its own, isolation). Deviation accepted by the human: (a) **case 4 on `origin/main`**: a reviewer expected `workspace.from main` to land on `origin/main` by a push; the carried rule does not (`main` is the default word, `named()` returns nothing for it, so with `merge.pr off` the task merges into the local checkout's branch: seen in r9). A named start lands on that branch at origin, also when it is origin's default: seen in r10 (origin `HEAD` = `develop`, `workspace.from develop`). No run landed on a branch literally called `main` at a bare origin; whether v1.0.0's rule should change is the human's call. (b) **no screen recording** (§10 asks for one): Tern's `record` films headless sessions only and `gdigrab` by title found the wrong window; evidence is screenshots, state, session and daemon-log files per run. (c) **elevated, copied credentials**: the proof ran in an elevated session ("Administrator:" shells) with omp using a *copy* of the user's settings and sign-in (deleted), so a non-elevated restore and a restore with a Tern-held omp handle were not tried. Earlier runs also leaked into the user's omp (worker daemon, real session dir) before the scratch agent dir existed; see the report.

Defects found and fixed on the way (each is a change in this branch): the harness `Ctrl` arrives as `meta` (`view/input.rs`); the board's rows had no `state`, so every task read "to do" and the Approve button never showed (`board/data.rs`); `pane.read` was refused, so the board typed its first prompt before omp had drawn anything, and its enter was lost (`pane.read` now goes to the window half, `layout.read`); the enter is sent 300 ms after the text (`host.luau`); a tab running `tern-wingman exec …` is no agent to Tern, so a restart left a shell: the tab now runs `omp <args>` itself, the task's environment comes from the `spawn` filter (the launch is also kept under its session), and the `reopen` filter takes `--session-id` off the line Tern adds `--resume` to (omp refuses both); clean-up could not ask what runs beside an idle agent (`pane.children` answers for an agent Tern reports at rest); a worktree folder something still held open after git removed it failed the clean-up for good (`remove_worktree`); omp's own folder variables now reach the task's tab (`board_env`). Later: `finish/cut_off.rs` continues a cut-off turn after a restart; the spawn filter finds a session in `--session-id <id>`, `--resume <id>` and `--resume <file>_<id>.jsonl` (checked in Lua 5.4: `evidence/spawn-filter-patterns.txt`); the `reopen` filter is scoped to the board's own sessions and strips a doubled `--resume`.

Left as they are: `exec`, `launch::argv`'s old form and `fallback`'s argv are unused by the board and still in the tree (dead code for the parity work to remove); `pane.process`; `pane.children` answers "nothing beside it" for any agent Tern reports at rest, so clean-up may close a tab that still runs a server the agent started; clean-up lists processes of unrelated agents that merely sit under the same temporary folder (it refuses to end them).

## Still to do before relying on this

- 5b: image paste not verified. Untested: a block event log confirming whether `Ctrl+v` reached the block as a paste (state4 log unavailable), and the chat's own attachment path.
- Spike host log: `probe.log` writes failed in state3 after truncation (a PowerShell file lock) and stayed empty in state4; fix the logging before relying on any log-only claim.
- 4b and 5a: verified on the spike after answering `focus`; the harness `stats caret` is still the generic flag, so the editor caret rests on the `.focused` class and the screenshot.
- 2: Delete and Copy from the row menu were not run.
- 9: `cx.agents:ask` was not run.
- 6: the `working` transition for the prompt-button turn was not logged in the same run.
- 10: the `ev.line` case (a wrapper typed at a shell prompt) was not run.
- The scratch folder `WNG-1\state\proj` could not be removed; a process held it. It is empty.

## The native board (HW-1 §9 step 6, first area; §11 "Board, native")

Built: the Rust `State` → `tern_sdk::ui` view with the host half's block (`crates/board/src/view/`): tabs (the filters, with counts), one table for the list (headings, tasks, automations and the "↓ n done" line are rows), the selected row's card (beside the list, under it where the window is narrow) and the whole-task page, the settings page, an automation's page, the `?` menu, the question and the paste-by-hand text as overlays, and the dock's editor with picture chips. Every button and every row-menu entry is a key of the board's key table (`k:<name>`), so a click and a key run the same update; no business logic is in the view. Tern draws every node with its own kit: Wingman links nothing of StencilKit. No ratatui fallback exists.

Gate: view snapshots (`crates/board/tests/snapshots/*.json`, `UPDATE_SNAPSHOTS=1 cargo test -p tw-board` rewrites them) and event tests (`crates/board/src/view/tests.rs`), plus the live run below, on Tern 1.0.1 (the isolated build of the step 1 spike), scratch daemon pipe, config, `LOCALAPPDATA` and board home; no omp was started.

| Check | Result |
|---|---|
| `Ctrl+Alt+W` (`meta+alt+w` in the harness) opens the board beside the focused pane, to its right, half and half; the repo is that pane's folder | **verified** (pane 5 and 9, 78×46 each; a task added in the box is `repo/1`). The block's own `cx.cwd` was empty: the host half reads the folder of the pane it was opened beside (`--from`) |
| Click on a row selects; click on a heading folds and unfolds; double click opens the whole task | **verified** (screenshots) |
| Click on a tab shows that filter; its count is the strip's | **verified** |
| Right click on a row: its menu (Put an agent on it, Remove, Pin, Archive, Whole task, Settings) | **verified** (Tern adds its own "Copy row") |
| `?` menu overlay, `↑ ↓` pick, esc closes; `ctrl+l` opens the question overlay, `n` closes it | **verified** |
| Typing in the dock editor, enter adds a task, esc puts the draft away | **verified** |
| Picture into the dock: harness `drop <editor> file x.png` arrives as `[Image 1]`, in the accent | **verified**. A picture pasted from the system clipboard (`ctrl+v`) **cannot work on Tern 1.0.1: a missing control at the plugin boundary**, see "Boundary notes" below |
| Settings page (`ctrl+e`): rows, picked row, `esc` back | **verified**; a value changed with enter was not (the row tried is typed, not a switch or choice) |
| Closing the board: `ctrl+c` twice ends the block (`block.exit` through the host half, which first clears the block's status: a block that says "blocked" asks before its pane closes, and the window half's `layout.close` did not close it); the board's process and tasks go on, and the board opened again shows the saved filter | **verified** |
| Serve restarted under open blocks: the host half tells the new serve every block (`open`) again | **verified** (without it a restarted serve lost the folder and created tasks in the plugin's own folder) |

Not covered: wheel (Tern scrolls its own table), drag-to-copy (Tern's own selection), `Alt+O` into an agent (the job calls Tern's `agent.focus`; no agent was running), the coordinator and the other areas of step 6.

Boundary notes for Tern (not worked around by reaching into it): an overlay's `actions` has no `outside` in the Rust SDK (set with `.prop`); a table has no group rows (headings are ordinary rows); a picture pasted from the system clipboard never reaches a plugin block: Tern 1.0.1 passes a block only the clipboard's text (`app/tern-plugins/src/block/input.rs`, `paste(text, _flavors)` sends `In::BlockPaste { text }` and says "the clipboard's other flavors stay behind"), so an image-only clipboard arrives as an empty paste and the board ignores it. A picture gets into the dock only as a file path (a drop, or a path pasted as text). What Tern would need to give a block: the pasted flavors (or a saved file's path) in the paste event. Not worked around, and not run live (it would overwrite the user's clipboard). A block does learn its width: the `resize(state, cols, rows, cx)` hook; the host half sends it to serve, which re-wraps the draft at the new width.

Clipboard: while checking the picture paste, an attempt to put a bitmap on the Windows clipboard was blocked by the execution policy, the `ctrl+v` that followed pasted whatever the clipboard held (nothing reached a task: the draft was put away), and the cleanup step then cleared the clipboard. Its earlier content was not saved and is lost. Nothing else of the user's machine was touched.

Several boards (review round): every board block has its own state in serve, keyed by its pane (wire: `pane` on `open`, `key`, `event`, `resize`, `close`, `view`). Checked live on Tern 1.0.1 (scratch daemon, three boards over two repos): a task typed in the board beside `repo2` was filed in `repo2` and the board beside `repo` kept its own header and list; ctrl+c twice closed only the board it was pressed in; closing the pane beside a board widened it and serve got a `resize`. The board's "copied" now goes to the block's `cx:copy` (`copy` message); that path is covered by a unit test of the sequence reading, not run live (it would overwrite the user's clipboard).

## The coordinators (HW-1 §9 step 6, the coordinator area; §11 "Coordinator and project coordinators")

Built: the Coordinator and a project coordinator per repo are omp tabs of the board's own record (`flow/src/coordinator/`: state, requests, pump, look, place for Tern, rules). The first message starts omp (`--session-id`), the rules are `AGENTS.md` in its folder (a project coordinator's: a file beside its state, passed on its launch), and the board reads what it said from omp's session file (`agents/talk.rs`, new omp reader). The dock is the quick-ask: enter sends to the Coordinator with the repo and the selected task kept beside the message, ctrl+s sends it with "start what you add", space on a repo's heading talks to its project coordinator, alt+o goes into its tab, alt+c hides its message; with `coordinator.agent none` the words are a task as before. The plugin command `ctrl+alt+k` and `tern-wingman coordinator open` go into the Coordinator from anywhere. The CLI (`src/cli`) is carried: `tern-wingman coordinator [tell|open|where|restart|new|stop] [--project REPO]`, and the board commands the Coordinator's rules name (the Coordinator's own pane is told apart by `TERN_WINGMAN_COORDINATOR`).

Tests: `tests/coordinator.rs`, `tests/talk_omp.rs` (fake plugin peer; the fake coordinator now writes omp's session file) and the dock/heading tests in `crates/board/src/view/tests.rs`. `sh scripts/check.sh` runs all of them.

Live, on Tern 1.0.1 in a scratch daemon (pipe `wng7-coord`, own config, `LOCALAPPDATA`, omp agent dir `PI_CODING_AGENT_DIR`, board home), real omp 19.7.1:

| Check | Result |
|---|---|
| Message typed in the dock (enter) starts a `Coordinator` tab running omp; the board shows "You: …" until omp answers, then its reply (`PONG`) in the dock and on the machine heading's card | **verified** |
| `tern-wingman coordinator tell --project repo …` starts a `repo coordinator` tab in the repo's folder with a conversation of its own; the two answer separately (`PONG`, `PROJ`) | **verified** |
| Daemon and window killed hard, window opened again with the same state: both coordinator tabs come back (same pane numbers), one omp each, on the same session file; no second tab and no second session | **verified** |
| A message sent after that goes into the restored omp, for the Coordinator (session `2a11dda8`) and, after a second restart of the same scratch, for the project coordinator (session `8fb18fe7`, `coordinator tell --project repo`): each answered from its first turn (`PONG`, `PROJ`), each session file gained the exchange (two user messages), no new session file, the saved session ids unchanged | **verified** |
| The plugin command "Go to the Wingman Coordinator" (chord `ctrl+alt+k`; `ctrl+alt+c` and `ctrl+alt+shift+w`/`m` are bound by Tern's preset and refused, with a WARN at window start) | **verified**: the host half forwards `open_coordinator` to serve (it dropped it before); with no Coordinator running the chord (sent as `meta+alt+k` by the harness) started it and its tab came to the front. Going in when it already runs: not run live (a tab switch to start from was not reachable with the harness keys), unit-tested by `go_in`'s use in `look` |
| `alt+o`, space on a repo heading | not run live (covered by `view/tests.rs`) |

Isolation: the first live run leaked: the daemon was started without `PI_CODING_AGENT_DIR`, so the coordinator's omp wrote its session into the real `~/.omp/agent/sessions/-tmp-hp-0-1784bd-WNG-7-live-twhome-data-coordinator-default-chat`. That folder (one session, a ping) was deleted from the real omp home; nothing else of the real omp home was touched. The board now also passes `PI_CODING_AGENT_DIR`, `PI_CONFIG_DIR`, `OMP_PROFILE` and `PI_PROFILE` on to a coordinator's tab, and the runs after the fix wrote only under the scratch agent dir (the real home was checked after each).

Not ported from v1.0.0: following a project coordinator's own /new (only the main Coordinator's is followed; a project coordinator shares its folder with the human's chats), the conversation list in the dock (only the latest message is drawn; the history is in the coordinator's tab), coordinator marks and times on heading rows, a coordinator's question counted under Needs you, the Coordinators filter, ctrl+s/ctrl+x on a heading to start or stop one; and, as TUI, herdr or kinds omp does not have: the frame tests of the box (`board_chat*`, `coordinator_chat*`), the sidebar, the move from the old space, `submit_coordinator.rs`'s enter-again cases for a program that drops the enter (the fake plugin takes every prompt), the sessions of other programs (`coordinator_sessions.rs`), and `coordinator doctor` queue naming.

## The workflow area on Tern (HW-1 §9 step 6, §11), WNG-8

Run live on Tern 1.0.1 (the isolated build), omp 19.7.1, a scratch daemon, window and `TERN_WINGMAN_HOME`, scratch omp agent dir (`PI_CODING_AGENT_DIR`), driven with the `tern-wingman` CLI against the running `serve`. The board block was never opened in these runs, so everything below also shows that `serve` does the work with the board closed.

| Area | Result |
|---|---|
| Delegation from a named branch (`workspace.from develop`), setup (`workspace.setup`), worktree and tab per task | **verified** (setup file present in the worktree) |
| Concurrency (`board.agents 1`) | **verified**: the second task read "waiting for a free slot, Q#1" and started when the first ended |
| Finish line, local origin (`merge.pr off`), approve, land on `origin/develop` | **verified** (A then B: B caught up on A's change and landed) |
| Plan first (`plan.approve you`) | **verified**: plan written and locked, nothing built until `approve`; then built, finished and landed |
| Limits (`limit.tokens 2k`) | **verified**: stopped at 2k tokens; raising the limit and `retry` carried on |
| Attempts (`attempts.by 2`, omp twice) | **verified**: two worktrees and tabs, `pick A` kept one and went on to review and land. Not at parity: attempt A's tab keeps the task title instead of "Agent A" (the plugin has no tab rename) |
| Automation, schedule, board closed | **verified**: `daily HH:MM` fired once (REPO-7), the task ran and landed |
| GitHub: PR, review round, squash merge (`merge.pr true`, `merge.by itself`, `review.when always`) | **verified** on a throwaway private repo (`striderZA/tw8-scratch`, now archived; PR 1: one review round, passed, merged) |
| GitHub: check fails, goes back to the agent, passes (`check.command` a script) | **verified** (PR 2: `checkFails` 1, two commits, merged) |
| Checks of GitHub Actions, `--when merged` and other board-event automations, blocked/permission and auth kinds, dependencies (`after`), the time limit (`limit.time`; only tokens ran live), delegation from here and outside git, Ctrl+R / Ctrl+L | tests only (after, limits_rest, workspace_start, lifecycle_more) |

What the live runs found and what was fixed in this task: a row of a task done several times said "Pick one of 0" (rows carried no attempts; `shown::states::read` now attaches them, and the keeper's limit tick now reads the attempts from the store); user-facing wording still said "herdr" (now Tern); the clean-up's other-pane scan runs only when the task ended (as v1), so deleting a task done several times no longer blames its own checkout.

Clean-up on Tern, as observed: `pane.process` is not answered by the plugin, so what runs beside an agent or in another pane of a task's tab cannot be told. A pane of yours in the space keeps the space (safe, and said); an idle agent's own program and children are closed with the tab; a worktree whose folder something else holds open (here the user's omp worker daemon's embed worker, which the scratch omp joined) is kept with "Still running, end it yourself". The tests that assumed v1's process listing are rewritten or dropped with the reason in the file (`cleanup_retry`, `cleanup_space`, `cleanup_owed`, `lifecycle_stop`).

Leak to know: the scratch omp joined the user's running omp worker daemon (`__omp_worker_daemon`, pid 31076 since Dec 18) for its embedding worker. Sessions went to the scratch agent dir (no WNG-8 sessions under `~/.omp/agent/sessions`); the daemon's own logs under `~/.omp/logs` and `~/.omp/agent/agent.db` changed, as they do for any omp run.

## Minimum Tern (release 0.1)

**1.0.1.** The plugin's window half calls `cx.hosts:send` (window.luau). On Tern 0.9.60 the window half fails at `window_start` with `attempt to call missing method 'send' of HostsCx`, so no window is ever known to the host and no tab opens; the board is unusable there. Seen when the 0.1 release run was started on the installed 0.9.60; the first release verified with it is 1.0.1 (the step 5 proof). The version between that added `send` is not known, so the minimum is the verified one, and `tern-wingman doctor` reports older Terns (`MIN_TERN`, doctor/tern.rs). The step 1 spike interactions marked 0.9.60 above do not use `cx.hosts:send`.

## The release 0.1 proof (HW-1 §10 rerun, WNG-11)

Windows 11, Tern **1.0.2** (the installed one; the user's updater replaced 0.9.60 during the run), omp 19.7.1, the 0.1.0 release archive unpacked and set up with `tern-wingman install` (so the install path is part of the proof), isolated daemon (`TERN_DAEMON_SOCKET`, `TERN_CONFIG_DIR`, `STENCIL_LOG_DIR`, `LOCALAPPDATA`), scratch home and omp agent dir, scratch repo with a bare `origin` (`merge.pr off`, `workspace.from develop`). Screenshots and the before/after listing of `~/.herdr-wingman` are in `C:\Users\u086578\.herdr-wingman\reports\tern-wingman\11\evidence\`.

| § 10 step | Result |
|---|---|
| 1 plugin starts `serve`, board opens | **verified** (palette, "wingman"; `a2.png`) |
| 2 add, delegate | **verified**: task added (CLI, shown live), delegated with the board's button; tab `repo/1 …`, worktree under the scratch home, branch `tw/1-…`, omp took the prompt (`a6.png`) |
| 3 finish line | **verified**: commit, check, omp review "Pass", ready to approve within about 2 minutes |
| 4 approve | **verified**: confirm dialog, `origin/develop` has the commit; branch and registered worktree gone, the agent tab gone. The emptied worktree folder remained (an omp process of the agent still had it) |
| 5 board pane closed (during the approval wait, not mid-turn) | **verified**: `serve` pid unchanged, state unchanged, board reopened from the palette |
| 6 window killed and reopened (during the approval wait) | **verified**: same `serve`, same state (`b2.png`) |
| 7 daemon and window killed while omp works | **partial**: Tern restored the panes (`restoring daemon panes`), the `reopen` filter ran, `serve` was spawned again, omp was resumed once (one `session_activation`, no second run). **Not verified: the continue.** In two runs (tasks 2 and 3) omp sat at its prompt after the resume with an aborted turn, and the board kept the task at "working" for more than 4 minutes without sending the cut-off "continue" (`finish/cut_off.rs`); it ran on 1.0.1 in the earlier proof. Cause not found in this run |
| 8 isolation | `~/.herdr-wingman`: only the live herdr-wingman board's own `keeper.json` and `sidebar.json` changed |

Also seen: **Tern 0.9.60 does not work with the plugin** (the host half fails to load with `tern.on: unknown host event "message"`, the window half with `missing method 'send' of HostsCx`); hence the minimum above.
