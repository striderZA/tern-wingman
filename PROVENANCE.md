# Provenance

Tern Wingman starts from code copied out of herdr-wingman. This file says what was carried, from where, and how each copied path differs from its source.

## Source

- Repository: herdr-wingman (local clone: C:/Jaco/projects/github/herdr-wingman)
- Tag: `v1.0.0` (annotated tag object `65bb5cf`; the commit it points at is `6fa82f8`)
- Licence: MIT, `Copyright (c) 2026 Elias Stravik`. The licence text is kept at the repository root in `LICENSE`.
- Seed commit in this repository: `90dea65b5022f76c15ce93777b70016fe4bcfc79` (`WIP: seed tw-core and tw-flow from herdr-wingman v1.0.0`), on branch `feat/2-bootstrap-and-seed-the-tern-wi`.
- Plan and reasoning: herdr-wingman's report for the Tern port (HW-1), sections 4.2 and 4.3.

The seed has no history of herdr-wingman. To see the source history of a path, use `git log v1.0.0 -- <path>` in herdr-wingman.

## What was carried

Per HW-1 section 4.2, grouped by what the plan said would happen. The status of each path is in the table below.

- **Carried as is** (plan: names change, logic does not): `core` modules `clock`, `err`, `json`, `text`, `util`, `disk`, `opener`, `check_progress`, `chat_only`, `board_rule`, `temp`, `gate`; `flow` modules `plan`, `limits`, `automations`, `sync`, `notify`, `turn`, `status_kept`. In the seed, most of these are verbatim; the ones marked adapted differ from v1.0.0 beyond the rename.
- **Carried and adapted** (plan: herdr calls replaced): `core/src/store`, `core/src/agents`, `core/src/sys`, `core/src/login_env.rs`, `core/src/research.rs`, `flow/src/runner.rs`, `flow/src/jobs.rs`, `flow/src/after`, `flow/src/finish`, `flow/src/land`, `flow/src/flow` (`git.rs`, `pr_cli.rs`, `send.rs`, `talk.rs`, `chat.rs`, `handled_turn.rs`, `task.rs`), `flow/src/leftovers`, `flow/src/submit`, `flow/src/keeper.rs`, `flow/src/shown`, `flow/src/delegate`, `flow/src/board/keys.rs`, `flow/src/board/remap.rs`.
- **Renamed only**: `flow/src/housekeeping/once.rs` (identical to v1.0.0 after the name substitutions).
- **Written new in this repository** (not in v1.0.0): `core/src/proc.rs`, the whole `core/src/tern/` module, `flow/src/names.rs`, `flow/src/tabs.rs`. `core/src/tern/api.rs` is new code for the Tern board's operations; it is not copied from herdr. `tern/cli.rs` holds the seam to the Tern layer (the `Peer` trait and `call`).

Files the plan marks to leave behind (section 4.3) are not carried: `core/src/herdr/*`, `palette.rs` (herdr's own Apache-2.0 source, not copied), the ratatui board crate (`crates/board`), `flow/src/flow` spaces, tabs, live, sidebar, pane owner and launcher, the coordinator, install, doctor, the herdr `extras/config`, the old-home migrations, the herdr theme, and the herdr packaging and media.

The non-omp kinds were removed after the seed (see "Tests dropped in the test pass" below); the rows of the table above still describe the v1.0.0 files and are kept as provenance.

## Status of each carried path

Status is measured against `v1.0.0` with the paths as they are there:

- **verbatim**: byte-identical to v1.0.0.
- **renamed**: identical to v1.0.0 after `sw_` to `tw_` and `HERDR_WINGMAN_` to `TERN_WINGMAN_` substitutions.
- **adapted**: differs from v1.0.0 beyond those renames (herdr calls replaced, names, or other edits).
- **new**: not in v1.0.0.

The column "v1.0.0 calls herdr::" marks files whose v1.0.0 version calls the herdr module; these are the adaptation points.

| Path | Status | Herdr coupling in v1.0.0 |
|---|---|---|
| `crates/core/Cargo.toml` | adapted |  |
| `crates/core/src/agents/access.rs` | verbatim |  |
| `crates/core/src/agents/adapter.rs` | adapted |  |
| `crates/core/src/agents/codex_trust.rs` | adapted |  |
| `crates/core/src/agents/efforts.rs` | adapted |  |
| `crates/core/src/agents/hand_limits.rs` | verbatim |  |
| `crates/core/src/agents/helpers.rs` | verbatim |  |
| `crates/core/src/agents/homes.rs` | verbatim |  |
| `crates/core/src/agents/installed.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/core/src/agents/kinds.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/core/src/agents/kinds/own.rs` | verbatim |  |
| `crates/core/src/agents/mod.rs` | verbatim |  |
| `crates/core/src/agents/model_refused.rs` | adapted |  |
| `crates/core/src/agents/models.rs` | verbatim |  |
| `crates/core/src/agents/models/listed.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/core/src/agents/models/say.rs` | verbatim |  |
| `crates/core/src/agents/models/server.rs` | verbatim |  |
| `crates/core/src/agents/opencode_v2.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/core/src/agents/pi_trust.rs` | verbatim |  |
| `crates/core/src/agents/prompts.rs` | verbatim |  |
| `crates/core/src/agents/provider_error.rs` | verbatim |  |
| `crates/core/src/agents/read_tokens.rs` | verbatim |  |
| `crates/core/src/agents/read_turn.rs` | adapted |  |
| `crates/core/src/agents/roles.rs` | verbatim |  |
| `crates/core/src/agents/scratch.rs` | verbatim |  |
| `crates/core/src/agents/screen_text.rs` | verbatim |  |
| `crates/core/src/agents/skills.rs` | verbatim |  |
| `crates/core/src/agents/skills/agy.rs` | verbatim |  |
| `crates/core/src/agents/skills/claude.rs` | verbatim |  |
| `crates/core/src/agents/skills/codex.rs` | verbatim |  |
| `crates/core/src/agents/skills/devin.rs` | verbatim |  |
| `crates/core/src/agents/skills/grok.rs` | verbatim |  |
| `crates/core/src/agents/skills/hermes.rs` | verbatim |  |
| `crates/core/src/agents/skills/omp.rs` | verbatim |  |
| `crates/core/src/agents/skills/omp_plugins.rs` | verbatim |  |
| `crates/core/src/agents/skills/opencode.rs` | adapted |  |
| `crates/core/src/agents/skills/pi.rs` | adapted |  |
| `crates/core/src/agents/skills/read.rs` | verbatim |  |
| `crates/core/src/agents/start.rs` | verbatim |  |
| `crates/core/src/agents/start_failed.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/core/src/agents/talk.rs` | verbatim |  |
| `crates/core/src/agents/talk_commands.rs` | verbatim |  |
| `crates/core/src/board_rule.rs` | verbatim |  |
| `crates/core/src/chat_only.rs` | adapted |  |
| `crates/core/src/check_progress.rs` | verbatim |  |
| `crates/core/src/clock.rs` | verbatim |  |
| `crates/core/src/disk.rs` | verbatim |  |
| `crates/core/src/err.rs` | verbatim |  |
| `crates/core/src/gate.rs` | verbatim |  |
| `crates/core/src/json.rs` | verbatim |  |
| `crates/core/src/lib.rs` | adapted |  |
| `crates/core/src/login_env.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/core/src/opener.rs` | verbatim |  |
| `crates/core/src/proc.rs` | new (not in v1.0.0) |  |
| `crates/core/src/research.rs` | adapted |  |
| `crates/core/src/status_words.rs` | verbatim |  |
| `crates/core/src/store/archived_repos.rs` | verbatim |  |
| `crates/core/src/store/attached.rs` | verbatim |  |
| `crates/core/src/store/attempts.rs` | verbatim |  |
| `crates/core/src/store/automations.rs` | adapted |  |
| `crates/core/src/store/check_runs.rs` | verbatim |  |
| `crates/core/src/store/failures.rs` | verbatim |  |
| `crates/core/src/store/fetch.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/core/src/store/files.rs` | verbatim |  |
| `crates/core/src/store/inbox.rs` | verbatim |  |
| `crates/core/src/store/key_gen.rs` | verbatim |  |
| `crates/core/src/store/keys.rs` | verbatim |  |
| `crates/core/src/store/keys_given.rs` | verbatim |  |
| `crates/core/src/store/marks.rs` | verbatim |  |
| `crates/core/src/store/mod.rs` | adapted |  |
| `crates/core/src/store/never_real.rs` | verbatim |  |
| `crates/core/src/store/old_research.rs` | verbatim |  |
| `crates/core/src/store/old_suggestions.rs` | verbatim |  |
| `crates/core/src/store/pins.rs` | verbatim |  |
| `crates/core/src/store/repos.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/core/src/store/retries.rs` | verbatim |  |
| `crates/core/src/store/reviews.rs` | verbatim |  |
| `crates/core/src/store/runs.rs` | verbatim |  |
| `crates/core/src/store/said_by.rs` | verbatim |  |
| `crates/core/src/store/settings/branch.rs` | adapted |  |
| `crates/core/src/store/settings/branch_kind.rs` | adapted |  |
| `crates/core/src/store/settings/change.rs` | verbatim |  |
| `crates/core/src/store/settings/coord.rs` | adapted |  |
| `crates/core/src/store/settings/from.rs` | verbatim |  |
| `crates/core/src/store/settings/issues.rs` | verbatim |  |
| `crates/core/src/store/settings/key_map.rs` | verbatim |  |
| `crates/core/src/store/settings/lookup.rs` | adapted |  |
| `crates/core/src/store/settings/migrate.rs` | verbatim |  |
| `crates/core/src/store/settings/mod.rs` | adapted |  |
| `crates/core/src/store/settings/places.rs` | verbatim |  |
| `crates/core/src/store/settings/show.rs` | adapted |  |
| `crates/core/src/store/settings/values.rs` | adapted |  |
| `crates/core/src/store/settings_list.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/core/src/store/task_cache.rs` | verbatim |  |
| `crates/core/src/store/tasks.rs` | verbatim |  |
| `crates/core/src/store/titles.rs` | verbatim |  |
| `crates/core/src/sys/mod.rs` | verbatim |  |
| `crates/core/src/sys/unix.rs` | verbatim |  |
| `crates/core/src/sys/windows.rs` | adapted |  |
| `crates/core/src/sys/windows/console.rs` | verbatim |  |
| `crates/core/src/sys/windows/local_stream.rs` | adapted |  |
| `crates/core/src/sys/windows/replace.rs` | adapted |  |
| `crates/core/src/temp.rs` | verbatim |  |
| `crates/core/src/tern/api.rs` | new (not in v1.0.0) |  |
| `crates/core/src/tern/busy.rs` | new (not in v1.0.0) |  |
| `crates/core/src/tern/cli.rs` | new (not in v1.0.0) |  |
| `crates/core/src/tern/launched.rs` | new (not in v1.0.0) |  |
| `crates/core/src/tern/mod.rs` | new (not in v1.0.0) |  |
| `crates/core/src/tern/procs.rs` | new (not in v1.0.0) |  |
| `crates/core/src/tern/turns.rs` | new (not in v1.0.0) |  |
| `crates/core/src/text.rs` | verbatim |  |
| `crates/core/src/util.rs` | verbatim |  |
| `crates/flow/Cargo.toml` | adapted |  |
| `crates/flow/src/actions/archive.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/actions/archive_done.rs` | adapted |  |
| `crates/flow/src/actions/archive_project.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/actions/filing.rs` | adapted |  |
| `crates/flow/src/actions/finish_line.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/actions/finish_stuck.rs` | verbatim |  |
| `crates/flow/src/actions/limits.rs` | adapted |  |
| `crates/flow/src/actions/mod.rs` | adapted |  |
| `crates/flow/src/actions/pins.rs` | verbatim |  |
| `crates/flow/src/actions/plan.rs` | adapted |  |
| `crates/flow/src/actions/settings.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/actions/shared.rs` | verbatim |  |
| `crates/flow/src/actions/start.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/actions/stop_ends.rs` | verbatim |  |
| `crates/flow/src/actions/talk.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/after.rs` | verbatim |  |
| `crates/flow/src/after/change.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/after/circle.rs` | adapted |  |
| `crates/flow/src/after/handed.rs` | verbatim |  |
| `crates/flow/src/after/pass.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/attempts.rs` | verbatim |  |
| `crates/flow/src/attempts/adopt.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/attempts/compare.rs` | adapted |  |
| `crates/flow/src/attempts/diff.rs` | verbatim |  |
| `crates/flow/src/attempts/fan_out.rs` | adapted |  |
| `crates/flow/src/attempts/place.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/attempts/settle.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/attempts/words.rs` | verbatim |  |
| `crates/flow/src/automations.rs` | adapted |  |
| `crates/flow/src/automations/command.rs` | verbatim |  |
| `crates/flow/src/automations/condition.rs` | verbatim |  |
| `crates/flow/src/automations/cron.rs` | verbatim |  |
| `crates/flow/src/automations/events.rs` | verbatim |  |
| `crates/flow/src/automations/fire.rs` | adapted |  |
| `crates/flow/src/automations/list.rs` | adapted |  |
| `crates/flow/src/automations/show.rs` | verbatim |  |
| `crates/flow/src/automations/tick.rs` | verbatim |  |
| `crates/flow/src/automations/told.rs` | verbatim |  |
| `crates/flow/src/automations/triggers.rs` | verbatim |  |
| `crates/flow/src/board/keys.rs` | adapted |  |
| `crates/flow/src/board/remap.rs` | adapted |  |
| `crates/flow/src/delegate.rs` | adapted |  |
| `crates/flow/src/delegate/config_lock.rs` | adapted |  |
| `crates/flow/src/delegate/from.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/delegate/jobs.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/delegate/launch.rs` | adapted |  |
| `crates/flow/src/delegate/rules.rs` | verbatim |  |
| `crates/flow/src/delegate/superpowers.rs` | verbatim |  |
| `crates/flow/src/delegate/worktree.rs` | verbatim |  |
| `crates/flow/src/finish.rs` | verbatim |  |
| `crates/flow/src/finish/already.rs` | verbatim |  |
| `crates/flow/src/finish/auto_merge.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/finish/chat.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/finish/chat_only.rs` | adapted |  |
| `crates/flow/src/finish/check_again.rs` | verbatim |  |
| `crates/flow/src/finish/check_run.rs` | verbatim |  |
| `crates/flow/src/finish/commit.rs` | verbatim |  |
| `crates/flow/src/finish/line.rs` | verbatim |  |
| `crates/flow/src/finish/model_refused.rs` | adapted |  |
| `crates/flow/src/finish/old_holds.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/finish/pipeline.rs` | adapted |  |
| `crates/flow/src/finish/pipeline_end.rs` | adapted |  |
| `crates/flow/src/finish/pr_title.rs` | verbatim |  |
| `crates/flow/src/finish/recover_job.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/finish/research.rs` | verbatim |  |
| `crates/flow/src/finish/restart.rs` | adapted |  |
| `crates/flow/src/finish/review.rs` | adapted |  |
| `crates/flow/src/finish/review_brief.rs` | verbatim |  |
| `crates/flow/src/finish/review_once.rs` | adapted |  |
| `crates/flow/src/finish/review_screen.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/finish/shared.rs` | adapted |  |
| `crates/flow/src/finish/sync_job.rs` | adapted |  |
| `crates/flow/src/finish/turn_ended.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/finish/waiting.rs` | verbatim |  |
| `crates/flow/src/flow/chat.rs` | verbatim |  |
| `crates/flow/src/flow/git.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/flow/handled_turn.rs` | adapted |  |
| `crates/flow/src/flow/mod.rs` | adapted |  |
| `crates/flow/src/flow/pr_cli.rs` | adapted |  |
| `crates/flow/src/flow/send.rs` | adapted |  |
| `crates/flow/src/flow/talk.rs` | verbatim |  |
| `crates/flow/src/flow/task.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/hook.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/hook/lost.rs` | adapted |  |
| `crates/flow/src/hook/reconcile.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/housekeeping.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/housekeeping/once.rs` | renamed (sw_ to tw_, HERDR_WINGMAN_ to TERN_WINGMAN_) |  |
| `crates/flow/src/housekeeping/prs.rs` | adapted |  |
| `crates/flow/src/jobs.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/keeper.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/land.rs` | verbatim |  |
| `crates/flow/src/land/checks.rs` | adapted |  |
| `crates/flow/src/land/cleanup.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/land/cleanup_ends.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/land/closes.rs` | verbatim |  |
| `crates/flow/src/land/direct.rs` | verbatim |  |
| `crates/flow/src/land/expected.rs` | verbatim |  |
| `crates/flow/src/land/in_use.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/land/merge.rs` | adapted |  |
| `crates/flow/src/land/readable.rs` | verbatim |  |
| `crates/flow/src/land/triggers.rs` | verbatim |  |
| `crates/flow/src/leftovers.rs` | adapted |  |
| `crates/flow/src/leftovers/builds.rs` | adapted |  |
| `crates/flow/src/leftovers/ends.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/leftovers/orphans.rs` | verbatim |  |
| `crates/flow/src/leftovers/procs.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/leftovers/room.rs` | adapted |  |
| `crates/flow/src/leftovers/sweep.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/limits/mod.rs` | verbatim |  |
| `crates/flow/src/limits/reached.rs` | adapted |  |
| `crates/flow/src/limits/run.rs` | verbatim |  |
| `crates/flow/src/limits/shown.rs` | verbatim |  |
| `crates/flow/src/limits/spent.rs` | verbatim |  |
| `crates/flow/src/limits/tick.rs` | verbatim |  |
| `crates/flow/src/names.rs` | new (not in v1.0.0) |  |
| `crates/flow/src/notify.rs` | verbatim |  |
| `crates/flow/src/plan.rs` | verbatim |  |
| `crates/flow/src/plan/build.rs` | adapted |  |
| `crates/flow/src/plan/lock.rs` | verbatim |  |
| `crates/flow/src/plan/presented.rs` | verbatim |  |
| `crates/flow/src/plan/review.rs` | verbatim |  |
| `crates/flow/src/plan/untouched.rs` | adapted |  |
| `crates/flow/src/plan/written.rs` | adapted |  |
| `crates/flow/src/runner.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/runner/outside.rs` | verbatim |  |
| `crates/flow/src/shown/ink.rs` | verbatim |  |
| `crates/flow/src/shown/mod.rs` | adapted |  |
| `crates/flow/src/shown/queue.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/shown/review_words.rs` | verbatim |  |
| `crates/flow/src/shown/row_says.rs` | verbatim |  |
| `crates/flow/src/shown/states.rs` | adapted |  |
| `crates/flow/src/shown/words.rs` | verbatim |  |
| `crates/flow/src/shown/wrap.rs` | verbatim |  |
| `crates/flow/src/state.rs` | verbatim |  |
| `crates/flow/src/status_kept.rs` | verbatim |  |
| `crates/flow/src/submit.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/submit/give_up.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/submit/unconfirmed.rs` | adapted | v1.0.0 calls herdr:: |
| `crates/flow/src/sync.rs` | verbatim |  |
| `crates/flow/src/sync/conflict.rs` | adapted |  |
| `crates/flow/src/sync/conflict_log.rs` | verbatim |  |
| `crates/flow/src/sync/merge_only.rs` | verbatim |  |
| `crates/flow/src/sync/probe.rs` | verbatim |  |
| `crates/flow/src/tabs.rs` | new (not in v1.0.0) |  |
| `crates/flow/src/turn.rs` | verbatim |  |

## Tests not carried in this seed

Test files of the v1.0.0 export left out of tests/ (one line each: file, reason).

- `tests/after.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/after_more.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/attempts_more.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/auto_merge.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/automations_triggers.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_chat_back.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_chat_scroll.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_colours_rest.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_coordinators.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_frames.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_layout_rest.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_list_empty_repos.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_list_rest.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_needs_rest.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_panel_form.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_resize.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_review.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_review_inks.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_rows.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_rows/measured.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_rows_fit.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_rows_fit_more.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_rows_tall.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_rows_tall_list.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_rows_wrap.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_rows_wrap_list.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_widths.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/board_widths_rest.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/check_progress_rest.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/common/board.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/fast.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/gate_more.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/guard.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/guard_rest.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/limits_more.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/plan_more.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/research_more.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/research_rest.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/submit_coordinator.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/talk_commands.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/talk_who.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/task_numbers.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/task_numbers_rest.rs`: uses a removed herdr-era module (cli, docs, extras, coordinator, board::run/view, or the board's view harness).
- `tests/attempts_rest.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/automations_open.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/automations_place.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/automations_rest.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_actions_rest.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_ask_bottom.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_chat_esc.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_chat_open.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_chat_sending.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_chat_yours.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_evidence.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_hints.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_landing.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_layout.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_list_carets.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_pending.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/plan_untouched.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/workspace_branch.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/workspace_from.rs`: drives the board's TUI harness (common::board, Board), whose modules are not in the crates yet.
- `tests/board_review_fit.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/board_review_panel.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/board_review_tags.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/common/mod.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/gate.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/gate_rounds.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/limits.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/limits_review.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/merge_rest.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/pull_requests_bb.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/pull_requests_checks.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/pull_requests_merge.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/pull_requests_no_checks_permission.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/retry.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/sync.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/sync_behind.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/sync_many.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/sync_remote.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/waiting_more.rs`: uses the board's row/live/sidebar/review view, not in the crates yet.
- `tests/agent_kinds/codex_trust.rs`: submodule of a file that is not carried (herdr-mentioning parent).
- `tests/agent_kinds/opencode_v2.rs`: submodule of a file that is not carried (herdr-mentioning parent).
- `tests/agent_kinds/pi_sessions.rs`: submodule of a file that is not carried (herdr-mentioning parent).
- `tests/agent_kinds/pi_trust.rs`: submodule of a file that is not carried (herdr-mentioning parent).
- `tests/agent_kinds/skills.rs`: submodule of a file that is not carried (herdr-mentioning parent).
- `tests/agent_kinds/skills_more.rs`: submodule of a file that is not carried (herdr-mentioning parent).
- `tests/board_chat/skills.rs`: submodule of a file that is not carried (herdr-mentioning parent).
- `tests/board_keys/coord_rows.rs`: submodule of a file that is not carried (herdr-mentioning parent).
- `tests/board_list/pinned.rs`: submodule of a file that is not carried (herdr-mentioning parent).
- `tests/review_kit/mod.rs`: submodule of a file that is not carried (herdr-mentioning parent).
- `tests/store/cache.rs`: submodule of a file that is not carried (herdr-mentioning parent).
- `tests/common/board.rs`: TUI harness (board modules not in the crates yet).
- `tests/common/agents.rs`, `herdr.rs`, `panes.rs`: herdr fake, replaced by `common/peer.rs` (fake Tern plugin, with `common/procs.rs` for processes and `common/worktrees.rs` for worktrees) and `common/script.rs` (scripted agent turns). `common/endings.rs` and `tests/fixtures/endings/` are carried from v1.0.0 (claude and pi endings; codex endings used by the carried helper tests).
- `tests/lifecycle.rs`, `tests/lifecycle/start_lost.rs`, `tests/github_templates.rs`: parent or asset missing (lifecycle/stop.rs mentions herdr; .github/PULL_REQUEST_TEMPLATE.md is not in this seed).
- `tests/review_kit/`, `tests/board_keys*.rs`, `tests/board_reply.rs`: review view / herdr host env.

## Tests dropped in the test pass (excluded agent kinds)

- `agent_versions::a_reviewer_that_quits_as_it_starts_says_what_it_printed` (tests/agent_versions.rs): Codex quit screen (excluded: Codex screens).
- `agent_versions::an_older_codex_works_and_reviews_without_the_flag_it_would_quit_on` (tests/agent_versions.rs): Codex startup screen for an older version (excluded: Codex screens).
- `agent_helpers::an_agent_asked_for_subagents_is_started_with_every_tool_and_told_it_may_use_them` (tests/agent_helpers.rs): loops over claude, codex and opencode; codex and opencode are excluded kinds.
- `helpers::a_claude_reviewer_whose_background_agent_is_still_at_work_is_waited_for` (tests/helpers.rs, file deleted): excluded agent kind (Claude Code background agents).
- `helpers::a_claude_worker_whose_background_agent_is_still_at_work_is_not_finished_until_it_is_back` (tests/helpers.rs, file deleted): excluded agent kind (Claude Code background agents).
- `helpers::a_codex_reviewer_whose_turn_ends_while_its_helper_is_at_work_is_waited_for` (tests/helpers.rs, file deleted): excluded agent kind (Codex helpers).
- `helpers::a_codex_reviewers_helper_finishing_its_turn_is_not_the_review_ending` (tests/helpers.rs, file deleted): excluded agent kind (Codex helpers).
- `helpers::a_codex_workers_helper_finishing_does_not_finish_the_task` (tests/helpers.rs, file deleted): excluded agent kind (Codex helpers).
- `helpers::a_quiet_helper_is_at_work_however_long_and_one_started_before_its_program_is_gone` (tests/helpers.rs, file deleted): excluded agent kind (Codex and Claude Code helpers).
- `helpers::a_reviewer_that_ended_without_a_verdict_is_started_once_more_by_itself_as_the_same_round` (tests/helpers.rs, file deleted): excluded agent kind (recorded Codex and Claude Code endings).
- `endings::a_provider_error_is_read_and_told_apart_as_passing_or_not` (tests/endings.rs, file deleted): excluded agent kind (its cases are recorded claude, codex and pi endings).
- `agent_versions::codex_is_given_no_daemon_only_from_the_version_that_has_it` (tests/agent_versions.rs, file deleted): excluded agent kind (Codex).
- `disk_space_kept::a_done_task_whose_agent_stays_open_loses_its_temporary_files_but_the_folders_its_program_keeps_for_itself` (tests/disk_space_kept.rs): excluded agent kind (Claude Code's `claude-<uid>` temporary folder).
- `disk_space_sweep::the_sweep_removes_what_ended_tasks_left_and_only_what_is_provably_the_board_s` (tests/disk_space_sweep.rs): excluded agent kind (Claude Code's `claude-<uid>` temporary folder).
- `auto_merge_line::auto_merge_turned_on_under_way_a_green_task_merges_at_the_reviewed_commit_one_you_stepped_into_asks_main_moving_does_not_stop_it` (tests/auto_merge_line.rs): excluded agent kind (every case reads the agent's conversation in Claude Code's format; omp has no conversation reader in the seed).

Test files and fixtures deleted (excluded agent kind):

- `tests/helpers.rs`: helper and background-agent tests, all for Claude Code and Codex.
- `tests/endings.rs`: provider-error cases on recorded claude, codex and pi endings.
- `tests/agent_versions.rs`: Codex's `--no-daemon` by version.
- `tests/common/endings.rs`: the recorded-ending writer and turn-end report, for claude, codex and pi only.
- `tests/fixtures/endings/`: 23 recorded endings (12 claude, 5 codex, 6 pi) and its `README.md`.

Kind code deleted (excluded agent kind; `kinds/own.rs` is replaced by `kinds/omp.rs`, which holds only omp):

- `crates/core/src/agents/kinds/own.rs`: the claude, codex and pi entries and their `CLAUDE_MODELS`.
- `crates/core/src/agents/codex_trust.rs`: Codex's trusted-folder table in its config.
- `crates/core/src/agents/pi_trust.rs`: pi's trust file.
- `crates/core/src/agents/opencode_v2.rs`: OpenCode 2's conversation start.
- `crates/core/src/agents/homes.rs`: Claude Code, Codex and pi home folders.
- `crates/core/src/agents/models/server.rs`: Codex's app-server model list.
- `crates/core/src/agents/helpers.rs`: Codex and Claude Code helpers (sub-agents, background agents).
- `crates/core/src/agents/scratch.rs`: Claude Code's `claude-<uid>` temporary folders.
- `crates/core/src/agents/talk_commands.rs`: Claude Code's command markup.
- `crates/core/src/agents/skills/agy.rs`, `claude.rs`, `codex.rs`, `devin.rs`, `grok.rs`, `hermes.rs`, `opencode.rs`, `pi.rs`: skill and command readers of the other programs.

Kept on purpose (not an excluded kind): `crates/core/src/agents/skills/omp.rs` names Claude Code's, Codex's and OpenCode's folders and plugin manifests (lines 51-145). omp reads those folders itself, so the lines stay.

Generic seams left in place for omp, which has no reader, hook or trust in the seed (kinds/omp.rs sets none of those flags): `adapter::transcript`, `latest_session`, `find_session_but` (None), `adapter::has_hook` (false), `adapter::hook_args` (None), `read_turn::read_turn`, `read_tokens::tokens`, `talk::talk_of`, `prompts::prompts_of` (all None). Callers already gate on the flags.
- module `store::settings::migrate` (crates/core/src/store/settings/migrate.rs, file deleted): legacy migration (excluded).
- module `store::old_research` (crates/core/src/store/old_research.rs, file deleted): legacy migration (excluded).
- module `store::old_suggestions` (crates/core/src/store/old_suggestions.rs, file deleted): legacy migration (excluded).
- module `finish::old_holds` (crates/flow/src/finish/old_holds.rs, file deleted): legacy migration (excluded).
