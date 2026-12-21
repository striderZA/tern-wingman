# Checked on Tern

What was observed on a real Tern build for each native interaction the Wingman board depends on (HW-1 revision 3, §9 step 1). Spike code is not in this repository; it lives in the task's scratch folder and was not landed.

Status key: **verified** = observed in a run recorded below; **not verified** = not observed, with the reason; **manual** = needs a person at a real window.

## Environment

- Tern version under test: **1.0.1**, source tag `v1.0.1` (commit `5803524438263d8d76024bfbcf373c4b27eaf4f1`), exported with `git archive` and built as an isolated release binary (`cargo build --release --locked -p tern`, 2899 s). The binary self-reports `tern 0.1.0 · Development build` because the export has no release metadata; the tag is the version of record.
- Installed Tern, not touched: **0.9.60** (commit `ce4a63c`), and the user's daemon (`tern-u086578`, pids 8280 and 25932) were left running and unchanged.
- Platform: Windows 11 (win32 10.0.26100), x64, RDP session 2, 2560×1440.
- omp: 19.7.1 (`omp --version`). The omp model used in the scratch run was Haiku 5.5 (1M).
- Isolation: the spike ran against its own daemon on `\\.\pipe\wng1-spike` with `TERN_CONFIG_DIR`, `TERN_BLOB_DIR` and `STENCIL_LOG_DIR` in the scratch folder. These were set explicitly on every call, and `TERN_PANE`, `TERN_PANE_SOCKET` and `TERN_IDENTITY` were unset.

## Results

| # | Interaction | Status | Observed outcome |
|---|---|---|---|
| 1 | Native table row click (`select` event) | manual | Not clicked. Needs a person at the window. |
| 2 | Native table row menu (`action` event) | manual | Not clicked. |
| 3 | Action button click (`action`) | manual | Not clicked. |
| 4 | Dock editor caret and focus | manual | Not tested. |
| 5 | Typing and image paste into a block | manual | Not tested. |
| 6 | `agent_state` window event | **verified** | Window half logged `agent_state` for the omp panes: `old=nil new=idle` on window start, `idle → working` when the probe's Enter was sent, `working → idle` at turn end. |
| 7 | `agent_finished` window event | **verified** | `agent_finished pane=21474836482 result=done` at the end of the prompted turn. A second omp pane (wrapper-launched) also logged `agent_finished … result=done` after its resumed turn. |
| 8 | Prompting the omp composer via `tern.pane.write` | **verified** | Five host timers (one per probe block) each wrote `wingman probe: reply with the word ok` (no Enter) into pane `21474836482`, and five more each wrote `\r`. The composer held the text five times (`tern capture 21474836482`); the first Enter submitted it, omp replied `ok`, and the turn ended. |
| 9 | `cx.agents:ask` into the omp composer | not verified | Not run; `pane.write` (item 8) was used instead. |
| 10 | `reopen` filter for omp launched through an exec wrapper | **verified (partly)** | After the scratch daemon was stopped and restarted, the host's `reopen` filter ran for the wrapper pane: `reopen command=C:/…/wingman-exec.cmd omp line=nil how=resume agent=omp`. `ev.line` was **nil** for this pane, so a filter matching on `ev.line` cannot see the wrapper. Whether the restored omp ran under the wrapper was not checked (no process tree was taken while the daemon ran). Only one `reopen` event was logged; the bare pane `21474836482` had no logged reopen, and the daemon and tern logs hold no `how` for it. |
| 11 | Timer-originated `wingman://` layout link | **verified** | A host-half timer called `BlockCx:open("wingman://probe-layout")` with no window key, and a second timer used `{window = ""}`. The window half's `tern.route.link` handler received `url=wingman://probe-layout` and `url=wingman://probe-layout-keyed` in each run. The repeats are one per accumulated probe block: `window_start` adds a block on every window start, and each restored block re-runs its timers. |

## Findings that change the plan

- **`tern.on("route.link")` is not a window event.** It fails with `unknown window event 'route.link'`, and the window half does not load. The link hook is `tern.route.link(fn)` (`docs/src/guides/routing.md`).
- **`tern.on("window_start", fn)` works** and opens a block on each window start, so the spike needed no GUI click to open the probe.
- **`reopen` gets `ev.line = nil` for a wrapper pane.** A wrapper-matching filter must key on `ev.command`, not `ev.line`.
- **Restored blocks multiply timers.** A daemon restart restores each block, so every restored probe block re-ran its `init`, timers and `pane.write`. Five `[host] init` lines (one per accumulated block) produced five writes into the composer. A real board must dedupe its timers per block (the review-queue pattern: a per-run state check).
- **A CLI inside a Tern pane binds to the user's daemon.** `TERN_PANE` and `TERN_PANE_SOCKET` name the live daemon; `tern ctl help` ignored the scratch `TERN_DAEMON_SOCKET` and reached `\\.\pipe\tern-u086578`. It only read help, but the board's own CLI calls from a pane must unset those variables.
- **Pane ids kept across a daemon restart in this run:** the wrapper pane (25769803778) and the bare pane (21474836482) kept their ids. This was seen once; do not rely on ids being stable across restarts without checking.

## Fallbacks

- Route link from a timer: the `window` key is optional; both forms reached `tern.route.link` in this build.
- Prompting omp: `tern.pane.write` text then `\r` works (item 8). `cx.agents:ask` is not verified, so it is not a relied-on fallback.

## Still to do before relying on this

- Items 1–5 need a person at a real window.
- Item 9 (`cx.agents:ask`) was not run.
- Item 10: the `reopen` filter for a wrapper needs a filter keyed on `ev.command`; that was not implemented in the spike. Whether the restored omp ran under the wrapper needs a process-tree check while the daemon runs.
