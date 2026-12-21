# Checked on Tern

What was observed on a real Tern build for each native interaction the Wingman board depends on (HW-1 revision 3, §9 step 1). Spike code is not in this repository; it lives in the task's scratch folder and was not landed. Evidence (logs, screenshots, the omp session files, the live process trees, the clipboard scripts) is in `C:\Users\u086578\.herdr-wingman\reports\tern-wingman\1\evidence\`.

Status: **verified** = observed in a logged run and saved in the evidence folder; **partial** = some of the interaction observed; **not verified** = not observed, with the reason.

## Environment

- Tern under test: **1.0.1**, source tag `v1.0.1` (commit `5803524438263d8d76024bfbcf373c4b27eaf4f1`), exported with `git archive`, built as an isolated release binary (`cargo build --release --locked -p tern`, 2899 s). It self-reports `tern 0.1.0 · Development build` because the export has no release metadata; the tag is the version of record.
- Installed Tern (`0.9.60`, commit `ce4a63c`) and the user's daemons (`tern-u086578`, `tern-u086578-admin`) were not modified or stopped.
- Platform: Windows 11 (win32 10.0.26100), x64, RDP session 2. The harness window is 1280×800.
- omp: 19.7.1, model Haiku 5.5 (1M).
- Isolation: a scratch daemon on `\\.\pipe\wng1-spike`, with `TERN_CONFIG_DIR`, `TERN_BLOB_DIR` and `STENCIL_LOG_DIR` in the scratch folder, set explicitly on every call. `TERN_PANE`, `TERN_PANE_SOCKET` and `TERN_IDENTITY` were unset. The window ran with `--control 47391`, driven by `tern ctl --control 47391`.
- omp isolation: the wrapper passes `--session-dir` to the scratch folder, so scratch sessions do not land in `~/.omp/agent/sessions`. omp still reads its config and credentials from the user's home. Session directories that earlier runs wrote under the real `~/.omp` were removed.
- Clipboard: the test saved the user's clipboard text, set an image for the paste test, and restored the text afterwards (`clipboard-saved-before.txt`, `clip-*.ps1`).

## Results

| # | Interaction | Status | Observed outcome |
|---|---|---|---|
| 1 | Table row click (`select`) | **verified** | `click 700 112` → `ev=select item=r2 id=main.0`; the row drew selected (`selected=r2` in the block). |
| 2 | Table row menu (`action`) | **partial** | Right-click opened Open / Delete / Copy. `click` on Open → `ev=action act=open item=r2`. Delete and Copy not clicked. |
| 3 | Action button (`action`) | **verified** | Ping → `ev=action act=ping`. Prompt pane → `ev=action act=prompt`. Buttons send their event through `actions = { click = "…" }`; the `act` prop on a button is not used. |
| 4 | Dock editor focus | **verified** | `ev=focus id=dock.0.draft` after a click on the dock editor, repeated in runs 2, 3 and 8. |
| 4b | Dock editor caret | **not verified** | `stats` reports `caret:true`, but that is the generic animating caret, not the editor's. `focused_element` stays `textarea.tv-input` (the terminal) even after the editor's focus event. |
| 5a | Typing into the dock editor | **not verified** | With focus confirmed (run 8), `type hi` left the editor empty (`editor-typed-hi.png`). No `edit` event was logged. The harness routes `type` to the focused DOM element, which stays the terminal text area. |
| 5b | Image paste into the dock editor | **not verified** | (i) Clipboard image set with `System.Windows.Forms.Clipboard::SetImage`, then `key ctrl+v` with the editor focused: no image and no event (`editor-paste.png`). The terminal input is the focused element. (ii) File drop of a PNG onto the focused editor (`drop 960 364 file …`): no visible change and no event (`editor-drop.png`). The harness has no clipboard command. |
| 6 | `agent_state` window event | **verified** | `old=nil new=idle` on start; `idle → working → idle` for a turn sent with `tern send <pane> text …` + `keys Enter` (run 5). The prompt-button turn in run 6 logged `agent_finished` only; its `working` transition was not logged. |
| 7 | `agent_finished` window event | **verified** | `agent_finished pane=4294967298 result=done` for both turns. |
| 8 | Prompting the omp composer via `tern.pane.write` | **verified** | The Prompt pane button wrote `wingman probe: reply with the word ok`, then `\r`, into the restored omp pane. omp replied `ok`. The session file gained that user message (two user messages total, no replay). |
| 9 | `cx.agents:ask` into the omp composer | **not verified** | Not run; `pane.write` was used. |
| 10 | `reopen` filter for omp launched through the exec wrapper | **verified** | The wrapper is launched with no arguments (`tern new tab -- wingman-exec.cmd`); its body is `omp --session-dir "<scratch>" %*`. After a daemon stop and restart with state kept, the reopen handler logged `reopen command=…\wingman-exec.cmd line=nil how=resume agent=omp`. The handler matches `ev.command` (ev.line is nil for this launch) and returns `wingman-exec-marked.cmd`, which logs a marker line to `reopen-marker.log` and then runs the same omp. The live process tree (`process-tree-filter.txt`) shows daemon → `pwsh` → `cmd /c wingman-exec-marked.cmd --resume …` → `omp --session-dir … --resume …` → supervised omp. The restored session had one user message: no prompt replay. |
| 11 | Timer-originated `wingman://` layout link | **verified** | A host timer called `BlockCx:open("wingman://probe-layout")`. The window's `tern.route.link` handler returned `{ block = "wingman-probe.inert" }`, and an inert block opened (`tern ls` lists `wingman-probe.inert`). Both the route delivery and the layout effect were observed. |

## Corrections to the earlier version of this document

- The earlier wrapper was `wingman-exec.cmd omp`, which put `omp` into `ev.command`. Tern appended `--resume`, so the restored omp ran `omp omp --resume …`, and the first prompt was sent again as a new turn. The wrapper is now launched with no arguments, and no prompt replay was seen.
- Restored probe blocks re-run their timers. Each daemon restart replays every saved block, so timers and `pane.write` run once per block. Restored blocks keep their original args, so the spike's `primary` gate does not stop the link timer on restore. Prompt delivery is therefore button-driven. A real board must dedupe per block.
- A `route.link` that opens a block with its own timer cascades (one new block every 4 s). The spike first did that and was stopped; the link now opens an inert block with no timer.
- `tern.on("route.link")` is not a window event. The hook is `tern.route.link(fn)`.
- A CLI run inside a Tern pane binds to the user's daemon through `TERN_PANE_SOCKET`. `tern ctl` ignored the scratch socket and read the user's daemon once (read-only help).
- A row's `act` in a button's props does not fire; buttons need `actions.click`.
- Earlier runs claimed editor typing and image paste as "manual". They were tested in run 8 and did not work in the spike; see 5a and 5b.

## Still to do before relying on this

- 5a and 5b: the dock editor did not accept typing, pasted images, or dropped files in this spike. Either the spike's editor needs a native text field with `features = {"edit"}` on a non-chat block, or the board's composer has to be driven through `send` events. Neither was tried.
- 4b: a caret check needs a real editor-level signal; the harness only reports the generic caret.
- 2: Delete and Copy from the row menu were not run.
- 9: `cx.agents:ask` was not run.
- 6: the `working` transition for the prompt-button turn was not logged in the same run.
- The scratch folder `state\proj` could not be removed; a process still held it. It is empty.
