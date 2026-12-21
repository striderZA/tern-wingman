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

Not yet seen on a real Tern (do these in step 5):
- the host and window halves load; `tern.process.spawn` of `tern-wingman serve` from `binary.txt`; the block's view, keys and `cx:status`;
- `wingman://layout?…` through `cx:open` from a stdout callback with a kept `EffectCx`, `route.link`, then `cx.layout:new_tab` with `{ focus = false }`, `cx.session:tab_of` and `name_tab`;
- `agent_state` and `agent_finished` forwarded by `cx.hosts:send`, and `message` answered with `true`;
- the `reopen` filter for a launch typed in a shell (`ev.line`), and that Tern keeps the `exec <name>` arguments of a tab's own command when it restores the pane (the spike kept a no-argument wrapper);
- the shape of `tern new tab --json` output (`fallback.rs` takes the first of `pane`, `pane_id`, `block`, `id`), `tern focus`, `tern close`.

Missing at the plugin boundary (reported, not worked around): `cx.layout:new_tab` returns a pane, not a tab, so a tab is named through `cx.session:tab_of`; a window half cannot be asked whether a window is attached, so no window is known only by silence (the host answers `no_window` until a window half has spoken; the window half beats every 2 s and the host answers `no_window` after 6 s without one, which is when the CLI is tried; a request that times out with a window believed present is an error, never retried (the tab may have opened)).

## The omp-only proof (HW-1 §9 step 5, §10)

Run on Windows 11 with Tern 1.0.1 (the isolated build of the step 1 spike), omp 19.7.1, the debug build of this branch. Evidence (screenshots of every step, the task record, the scripts that set up and tore down the scratch) is in `C:\Users\u086578\.herdr-wingman\reports\tern-wingman\5\evidence\`; the full account is `report.md` beside it.

Setup: a scratch Tern daemon (`\\.\pipe\wng5-proof`), its own `TERN_CONFIG_DIR`, `STENCIL_LOG_DIR`, `LOCALAPPDATA` and omp agent dir (`PI_CODING_AGENT_DIR`, a copy of the settings and sign-in), its own window with `--control`, a scratch `TERN_WINGMAN_HOME`, a scratch repo with a bare `origin` (`merge.pr off`, `workspace.from develop`, a check command). `TERN_BLOB_DIR` is an output of Tern 1.0.1 (it sets it in every pane), not a setting: the blob cache is under `%LOCALAPPDATA%\Tern`, so the scratch Tern got its own `LOCALAPPDATA`.

| § 10 step | Result |
|---|---|
| 1 Window opens, board opens empty | **verified** (the board command is a no-op until the plugin is Ready: the first run after a fresh start must wait) |
| 2 Add a task, delegate | **verified** with the harness `key Ctrl+s` (Tern's scripted window sends its primary modifier as `meta`; a real keyboard's `ctrl` was not tried); the tab opened in a worktree under the scratch home on `tw/1-…`, the first prompt was taken, the row went to working |
| 3 Finish line | **verified**: commit, check, review by an omp reviewer (it failed the work once, the agent fixed it, it passed), "ready to approve". With `merge.pr off` nothing is pushed before approval |
| 4 Approve, land, clean up | **verified, with a deviation**: `Ctrl+L`, then `y`; the branch, the worktree and the tab are gone. It landed on `origin/develop`, not `origin/main` as §10 says: with `merge.pr off` the board pushes only to a branch the task started from by name, and never to `main` (it merges into the checkout instead). The scratch repo was set to start from `develop` to prove the push |
| 5 Close the board pane during step 3 | **verified**: `serve` and omp kept their pids, the stage went on, the command reopened the board in the same state |
| 6 Close the window, reopen | **verified**: daemon, `serve` and omp untouched, same state in the new window (every window open adds a shell tab: Tern's own behaviour) |
| 7 Stop and start the daemon while omp works | **partial: open blocker**. Verified: the block came back from `save`, `serve` ran again, Tern resumed omp once (one `omp` process pair, the same session, the same pane, one user message in the session file, no double run). Not met: the resumed agent stopped at its prompt ("prior OMP process exited before recording tool result(s)") and the task did not move until a person typed "continue" in its pane. The board does not continue a cut-off turn by itself |
| 8 Isolation | **verified for the final run only**; earlier runs leaked (see the report) |

**Verdict: not a clean pass.** Steps 1–3, 5, 6 and 8 hold; step 4 landed on `origin/develop` instead of `origin/main`; step 7 is partial: Tern resumes the agent exactly once and the task re-links, but the cut-off turn is not continued by the board, so the task stalled until a person typed "continue". §10 also asks for a short screen recording: **there is none** (Tern's `record` films only headless runs; an attempt to film the window with `ffmpeg gdigrab` found the wrong window and was dropped), so the evidence is a harness screenshot of every step. The proof ran on Windows only, in an elevated session (the scratch Tern's shells are titled "Administrator:"), and the scratch omp used a copy of the user's real omp settings and sign-in (`config.yml`, `models.yml`, `settings.json`, `agent.db*`, in the scratch folder, removed with it). The first prompt of every run went to the real model (Haiku 5.5): a few cents.

Defects found and fixed on the way (each is a change in this branch): the harness `Ctrl` arrives as `meta` (`view/input.rs`); the board's rows had no `state`, so every task read "to do" and the Approve button never showed (`board/data.rs`); `pane.read` was refused, so the board typed its first prompt before omp had drawn anything, and its enter was lost (`pane.read` now goes to the window half, `layout.read`); the enter is sent 300 ms after the text (`host.luau`); a tab running `tern-wingman exec …` is no agent to Tern, so a restart left a shell: the tab now runs `omp <args>` itself, the task's environment comes from the `spawn` filter (the launch is also kept under its session), and the `reopen` filter takes `--session-id` off the line Tern adds `--resume` to (omp refuses both); clean-up could not ask what runs beside an idle agent (`pane.children` answers for an agent Tern reports at rest); a worktree folder something still held open after git removed it failed the clean-up for good (`remove_worktree`); omp's own folder variables now reach the task's tab (`board_env`).

Left as they are: `exec`/`launch.rs` still carry the launcher (unused by the board now); `pane.process`; the board does not resume work after a restart by itself; clean-up lists processes of unrelated agents that merely sit under the same temporary folder (it refuses to end them).

## Still to do before relying on this

- 5b: image paste not verified. Untested: a block event log confirming whether `Ctrl+v` reached the block as a paste (state4 log unavailable), and the chat's own attachment path.
- Spike host log: `probe.log` writes failed in state3 after truncation (a PowerShell file lock) and stayed empty in state4; fix the logging before relying on any log-only claim.
- 4b and 5a: verified on the spike after answering `focus`; the harness `stats caret` is still the generic flag, so the editor caret rests on the `.focused` class and the screenshot.
- 2: Delete and Copy from the row menu were not run.
- 9: `cx.agents:ask` was not run.
- 6: the `working` transition for the prompt-button turn was not logged in the same run.
- 10: the `ev.line` case (a wrapper typed at a shell prompt) was not run.
- The scratch folder `WNG-1\state\proj` could not be removed; a process held it. It is empty.
