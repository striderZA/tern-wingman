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
| 4b | Dock editor caret | **verified** | The spike answers the editor's `focus` event with `cx:frame({{"focus", ev.id}})` (`frame focus id=dock.0.draft` in the spike log). The editor then carries `.focused` (DOM `sf sf-editor focused`), and `evidence/editor-clean-hi.png` shows the caret after `hi` with the accent ring. The harness `stats caret:true` is still the generic `animating` flag; the editor caret is shown by `.focused` and the screenshot. `focused_element` reads `textarea.tv-input`, yet keys reach the block (see 5a). |
| 5a | Typing into the dock editor | **verified** | Earlier attempts failed because the block never answered `focus` and kept no text in state. With the focus answer and a `key` handler that inserts `k.text` at `state.cursor` (`state3`, clean run): `click [role=textbox]` then `type hi` logs `key name=h text=h` and `key name=i text=i`; the editor's DOM text is `hi`, and the main pane renders `draft=hi` from the same state (`evidence/editor-clean-hi.png`). Note: the clean run's `probe.log` stayed empty, so the key events are shown by the DOM and screenshot, not by the log. The earlier failed attempts (no focus answer, `tern send` to the block, DOM focus without the handler) are not re-run here. |
| 5b | Image paste into the dock editor | **not verified** | Rerun with the focus answer in place: a real bitmap on the Windows clipboard, editor focused, `key ctrl+v` reached the block as `key name=v text=nil ctrl=false`, not as a paste. The draft stayed `hi`, so no paste event reached the block and no image appeared. The harness `key` path did not deliver the Ctrl modifier. File drop of a PNG onto the editor left it unchanged (`editor-v3-drop.png`). `harness.md` documents no clipboard command. The user's clipboard was restored to its text afterwards. |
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

## Still to do before relying on this

- 5b: image paste not verified. Untested: a `paste` delivered with the Ctrl modifier set (the harness logged `ctrl=false`), and the chat's own attachment path.
- 4b and 5a: verified on the spike after answering `focus`; the harness `stats caret` is still the generic flag, so the editor caret rests on the `.focused` class and the screenshot.
- 2: Delete and Copy from the row menu were not run.
- 9: `cx.agents:ask` was not run.
- 6: the `working` transition for the prompt-button turn was not logged in the same run.
- 10: the `ev.line` case (a wrapper typed at a shell prompt) was not run.
- The scratch folder `WNG-1\state\proj` could not be removed; a process held it. It is empty.
