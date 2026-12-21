# Checked on Tern

What was observed on a real Tern build for each native interaction the Wingman board depends on (HW-1 revision 3, §9 step 1). Spike code is not in this repository; it lives in the task's scratch folder and was not landed.

Status key: **verified** = observed in a run recorded below; **not verified** = not observed, with the reason; **manual** = needs a person at a real window.

## Environment

- Tern version under test: **1.0.1**, source tag `v1.0.1` (commit `5803524438263d8d76024bfbcf373c4b27eaf4f1`), exported with `git archive` and built as an isolated release binary (`cargo build --release --locked -p tern`, 2899 s). The binary self-reports `tern 0.1.0 · Development build` because the export has no release metadata; the tag is the version of record.
- Installed Tern, not touched: **0.9.60** (commit `ce4a63c`).
- Platform: Windows 11 (win32 10.0.26100), x64, RDP session 2, 2560×1440.
- omp: 19.7.1 (not run in the spike).
- Isolation: the spike ran against its own daemon on `\\.\pipe\wng1-spike` with `TERN_CONFIG_DIR`, `TERN_BLOB_DIR` and `STENCIL_LOG_DIR` in the scratch folder. Those variables were set explicitly on every call, and `TERN_PANE`, `TERN_PANE_SOCKET` and `TERN_IDENTITY` were unset.

## Results

| # | Interaction | Status | Observed outcome |
|---|---|---|---|
| 1 | Native table row click (`select` event) | manual | Not clicked. Needs a person at the window. |
| 2 | Native table row menu (`action` event) | manual | Not clicked. |
| 3 | Action button click (`action`) | manual | Not clicked. |
| 4 | Dock editor caret and focus | manual | Not tested. |
| 5 | Typing and image paste into a block | manual | Not tested. |
| 6 | `agent_state` window event | not verified | No omp agent block was started, so no state change was observed. |
| 7 | `agent_finished` window event | not verified | Same as 6. |
| 8 | Prompting the omp composer via `tern.pane.write` | not verified | Not run: the spike's prompt branch is disabled (`target = nil`); no pane was written. |
| 9 | `cx.agents:ask` into the omp composer | not verified | Not run. |
| 10 | `reopen` filter for omp launched through an exec wrapper | not verified | Not run: needs an omp pane and a daemon stop/start, which were not done. The filter's contract is documented (`docs/src/guides/hooks.md`, "The reopen filter"). |
| 11 | Timer-originated `wingman://` layout link | **verified** | A host-half timer called `BlockCx:open("wingman://probe-layout")` with no window key, and a second timer called `open("wingman://probe-layout-keyed", {window = ""})`. In a clean run (daemon and window restarted), the window half's `tern.route.link` handler received both: `route.link url=wingman://probe-layout pane=12884901891` and `route.link url=wingman://probe-layout-keyed …`. The keyed open logged four times and the unkeyed one twice in the same run; the repeats are not explained. |

## Findings that change the plan

- **`tern.on("route.link")` is not a window event.** It fails with `unknown window event 'route.link'` and the window half does not load. The link hook is `tern.route.link(fn)` (`docs/src/guides/routing.md`).
- **`tern.on("window_start", fn)` works** and reliably opens a block on each window start (used by the spike to open the probe block without a GUI click).
- **Host-half logs go to the daemon's VM**; `process.run` with `env` is a usable way to write a log file from both halves.
- **Running a CLI inside a Tern pane binds it to the user's daemon.** In a pane, `TERN_PANE` and `TERN_PANE_SOCKET` name the live daemon. `tern ctl help` ignored the scratch `TERN_DAEMON_SOCKET` and contacted the user's `\\.\pipe\tern-<user>`. It only read help, but a board that runs its own CLI calls from a pane must unset those variables or pass `--window`/a socket explicitly. Only `ctl`'s behavior was checked this way; other subcommands were not compared.
- **Restart of the scratch daemon re-inits blocks restored from its save state** (several `[host] init` lines with earlier pane ids). A clean run needs a stopped daemon with an empty state folder.

## Fallbacks

- Route link from a timer: the `window` key is optional. Both forms reached `route.link` in this build, so no fallback is needed for item 11.
- No fallback verified yet for items 1–10. The board design in §5.3 relies on `cx.agents:ask` and `pane.write`; these still need an omp pane and a second run.

## Still to do before relying on this

Items 1–5 need a person at a real window. Items 6–10 need one omp agent block in the scratch daemon, one `tern.pane.write` target, and a stop/start of the scratch daemon for the reopen filter. None of these is marked verified.
