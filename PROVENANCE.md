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

Per HW-1 section 4.2 (carried, renamed, or adapted) and section 4.3 (left behind). Each row in the table below states the status of one path.

- **Carried as is**: core modules `clock`, `err`, `json`, `text`, `util`, `disk`, `opener`, `check_progress`, `chat_only`, `board_rule`, `temp`, `gate`; flow modules `plan`, `limits`, `automations`, `sync`, `notify`, `turn`, `status_kept`.
- **Carried and adapted**: `core/src/store`, `core/src/agents` (omp only), `core/src/sys`, `core/src/login_env.rs`, `core/src/research.rs`, the flow workflow modules (`runner`, `delegate`, `finish`, `land`, `attempts`, `submit`, `shown`, `leftovers`, `actions`, `plan`, `keeper`), and `crates/board` (state and update only: `board/state.rs`, `board/update/`, `board/data.rs`, `board/job.rs`, `board/tags.rs`, `board/skills.rs`).
- **New in this repository** (release 0.1): `crates/flow/src/install/` (install, update, rollback, uninstall; HW-1 section 7.3), `scripts/package.sh`, `scripts/licenses.sh`, `deny.toml`, `about.toml`, `about.hbs`, `.github/workflows/release.yml`, `rust-toolchain.toml`, `docs/install.md`.
- **New in this repository**: `core/src/proc.rs`, the `core/src/tern/` module (Tern seam: `cli.rs` Peer trait and `api.rs` one-line ops), `flow/src/names.rs`, `flow/src/tabs.rs`, `flow/src/finish/*` glue, and `crates/board/src/board/update/*` edits where noted in the table.
- **Not carried** (section 4.3): `core/src/herdr/*`, `palette.rs` (herdr's Apache-2.0 source), the ratatui board view/run/textbox and their TUI test harness, `flow/src/flow` spaces, tabs, live, sidebar, pane owner and launcher, the coordinator's herdr placement and sidebar (its other files, and the commands `src/cli`, were carried in the coordinator area and adapted), install, doctor, extras/config, the old-home migrations, the herdr theme, herdr packaging and media, and every non-omp agent kind (claude, codex, pi, opencode and others).
- Herdr-only settings (`board.theme`, `board.open`) were removed from `settings_list.rs`. `workspace.cleanup` and `review.afterChat` were re-worded in Tern terms.

## Status of each carried path

Generated from the working tree by comparing each path with `v1.0.0` (rename substitutions: `HERDR_WINGMAN_`, `.herdr-wingman`, `herdr-wingman` to Tern names; `sw_`/`sw::` to `tw_`/`tw_flow::`).

- **verbatim**: byte-identical to v1.0.0.
- **renamed**: identical to v1.0.0 after the substitutions above.
- **adapted**: differs beyond those renames.
- **new**: not in v1.0.0.

Counts: 338 paths: 108 verbatim, 36 renamed, 178 adapted, 16 new.

| Path | Status |
|---|---|
| `.github/workflows/ci.yml` | adapted |
| `LICENSE` | adapted |
| `crates/board/Cargo.toml` | adapted |
| `crates/board/src/board/data.rs` | adapted |
| `crates/board/src/board/job.rs` | adapted |
| `crates/board/src/board/mod.rs` | adapted |
| `crates/board/src/board/skills.rs` | adapted |
| `crates/board/src/board/state.rs` | adapted |
| `crates/board/src/board/tags.rs` | verbatim |
| `crates/board/src/board/update/actions.rs` | adapted |
| `crates/board/src/board/update/ask.rs` | verbatim |
| `crates/board/src/board/update/autos.rs` | verbatim |
| `crates/board/src/board/update/beat.rs` | adapted |
| `crates/board/src/board/update/chat.rs` | adapted |
| `crates/board/src/board/update/depth.rs` | verbatim |
| `crates/board/src/board/update/done.rs` | adapted |
| `crates/board/src/board/update/edit.rs` | adapted |
| `crates/board/src/board/update/fold_heights.rs` | adapted |
| `crates/board/src/board/update/heads.rs` | adapted |
| `crates/board/src/board/update/keys.rs` | adapted |
| `crates/board/src/board/update/landing.rs` | verbatim |
| `crates/board/src/board/update/link.rs` | verbatim |
| `crates/board/src/board/update/list.rs` | adapted |
| `crates/board/src/board/update/menu.rs` | adapted |
| `crates/board/src/board/update/mod.rs` | adapted |
| `crates/board/src/board/update/mouse.rs` | adapted |
| `crates/board/src/board/update/paste.rs` | verbatim |
| `crates/board/src/board/update/pending.rs` | adapted |
| `crates/board/src/board/update/pinned.rs` | verbatim |
| `crates/board/src/board/update/setup.rs` | adapted |
| `crates/board/src/board/update/shows.rs` | adapted |
| `crates/board/src/board/update/size.rs` | verbatim |
| `crates/board/src/board/update/skills.rs` | adapted |
| `crates/board/src/lib.rs` | adapted |
| `crates/core/Cargo.toml` | adapted |
| `crates/core/src/agents/access.rs` | verbatim |
| `crates/core/src/agents/adapter.rs` | adapted |
| `crates/core/src/agents/efforts.rs` | renamed |
| `crates/core/src/agents/hand_limits.rs` | verbatim |
| `crates/core/src/agents/installed.rs` | adapted |
| `crates/core/src/agents/kinds.rs` | adapted |
| `crates/core/src/agents/kinds/omp.rs` | new |
| `crates/core/src/agents/mod.rs` | adapted |
| `crates/core/src/agents/model_refused.rs` | adapted |
| `crates/core/src/agents/models.rs` | adapted |
| `crates/core/src/agents/models/listed.rs` | adapted |
| `crates/core/src/agents/models/say.rs` | adapted |
| `crates/core/src/agents/prompts.rs` | adapted |
| `crates/core/src/agents/provider_error.rs` | verbatim |
| `crates/core/src/agents/read_tokens.rs` | adapted |
| `crates/core/src/agents/read_turn.rs` | adapted |
| `crates/core/src/agents/roles.rs` | verbatim |
| `crates/core/src/agents/screen_text.rs` | verbatim |
| `crates/core/src/agents/skills.rs` | adapted |
| `crates/core/src/agents/skills/omp.rs` | adapted |
| `crates/core/src/agents/skills/omp_plugins.rs` | adapted |
| `crates/core/src/agents/skills/read.rs` | verbatim |
| `crates/core/src/agents/start.rs` | adapted |
| `crates/core/src/agents/start_failed.rs` | adapted |
| `crates/core/src/agents/talk.rs` | adapted |
| `crates/core/src/board_rule.rs` | verbatim |
| `crates/core/src/chat_only.rs` | verbatim |
| `crates/core/src/check_progress.rs` | renamed |
| `crates/core/src/clock.rs` | verbatim |
| `crates/core/src/disk.rs` | renamed |
| `crates/core/src/err.rs` | verbatim |
| `crates/core/src/gate.rs` | verbatim |
| `crates/core/src/json.rs` | verbatim |
| `crates/core/src/lib.rs` | adapted |
| `crates/core/src/login_env.rs` | adapted |
| `crates/core/src/opener.rs` | verbatim |
| `crates/core/src/proc.rs` | new |
| `crates/core/src/research.rs` | adapted |
| `crates/core/src/status_words.rs` | verbatim |
| `crates/core/src/store/archived_repos.rs` | renamed |
| `crates/core/src/store/attached.rs` | renamed |
| `crates/core/src/store/attempts.rs` | renamed |
| `crates/core/src/store/automations.rs` | adapted |
| `crates/core/src/store/check_runs.rs` | verbatim |
| `crates/core/src/store/failures.rs` | verbatim |
| `crates/core/src/store/fetch.rs` | adapted |
| `crates/core/src/store/files.rs` | adapted |
| `crates/core/src/store/inbox.rs` | verbatim |
| `crates/core/src/store/key_gen.rs` | verbatim |
| `crates/core/src/store/keys.rs` | adapted |
| `crates/core/src/store/keys_given.rs` | renamed |
| `crates/core/src/store/marks.rs` | verbatim |
| `crates/core/src/store/mod.rs` | adapted |
| `crates/core/src/store/never_real.rs` | adapted |
| `crates/core/src/store/pins.rs` | verbatim |
| `crates/core/src/store/repos.rs` | adapted |
| `crates/core/src/store/retries.rs` | renamed |
| `crates/core/src/store/reviews.rs` | verbatim |
| `crates/core/src/store/runs.rs` | verbatim |
| `crates/core/src/store/said_by.rs` | verbatim |
| `crates/core/src/store/settings/branch.rs` | adapted |
| `crates/core/src/store/settings/branch_kind.rs` | verbatim |
| `crates/core/src/store/settings/change.rs` | adapted |
| `crates/core/src/store/settings/coord.rs` | verbatim |
| `crates/core/src/store/settings/from.rs` | verbatim |
| `crates/core/src/store/settings/issues.rs` | verbatim |
| `crates/core/src/store/settings/key_map.rs` | verbatim |
| `crates/core/src/store/settings/lookup.rs` | verbatim |
| `crates/core/src/store/settings/mod.rs` | adapted |
| `crates/core/src/store/settings/places.rs` | adapted |
| `crates/core/src/store/settings/show.rs` | adapted |
| `crates/core/src/store/settings/values.rs` | adapted |
| `crates/core/src/store/settings_list.rs` | adapted |
| `crates/core/src/store/task_cache.rs` | adapted |
| `crates/core/src/store/tasks.rs` | adapted |
| `crates/core/src/store/titles.rs` | verbatim |
| `crates/core/src/sys/mod.rs` | verbatim |
| `crates/core/src/sys/unix.rs` | verbatim |
| `crates/core/src/sys/windows.rs` | verbatim |
| `crates/core/src/sys/windows/console.rs` | verbatim |
| `crates/core/src/sys/windows/local_stream.rs` | verbatim |
| `crates/core/src/sys/windows/replace.rs` | verbatim |
| `crates/core/src/temp.rs` | adapted |
| `crates/core/src/tern/api.rs` | new |
| `crates/core/src/tern/busy.rs` | new |
| `crates/core/src/tern/cli.rs` | new |
| `crates/core/src/tern/launched.rs` | new |
| `crates/core/src/tern/mod.rs` | new |
| `crates/core/src/tern/procs.rs` | new |
| `crates/core/src/tern/turns.rs` | new |
| `crates/core/src/text.rs` | verbatim |
| `crates/core/src/util.rs` | verbatim |
| `crates/flow/Cargo.toml` | adapted |
| `crates/flow/src/actions/archive.rs` | adapted |
| `crates/flow/src/actions/archive_done.rs` | adapted |
| `crates/flow/src/actions/archive_project.rs` | adapted |
| `crates/flow/src/actions/filing.rs` | adapted |
| `crates/flow/src/actions/finish_line.rs` | adapted |
| `crates/flow/src/actions/finish_stuck.rs` | verbatim |
| `crates/flow/src/actions/limits.rs` | adapted |
| `crates/flow/src/actions/mod.rs` | verbatim |
| `crates/flow/src/actions/pins.rs` | renamed |
| `crates/flow/src/actions/plan.rs` | adapted |
| `crates/flow/src/actions/settings.rs` | adapted |
| `crates/flow/src/actions/shared.rs` | verbatim |
| `crates/flow/src/actions/start.rs` | adapted |
| `crates/flow/src/actions/stop_ends.rs` | verbatim |
| `crates/flow/src/actions/talk.rs` | adapted |
| `crates/flow/src/after.rs` | renamed |
| `crates/flow/src/after/change.rs` | adapted |
| `crates/flow/src/after/circle.rs` | verbatim |
| `crates/flow/src/after/handed.rs` | verbatim |
| `crates/flow/src/after/pass.rs` | adapted |
| `crates/flow/src/attempts.rs` | verbatim |
| `crates/flow/src/attempts/adopt.rs` | adapted |
| `crates/flow/src/attempts/compare.rs` | adapted |
| `crates/flow/src/attempts/diff.rs` | verbatim |
| `crates/flow/src/attempts/fan_out.rs` | verbatim |
| `crates/flow/src/attempts/place.rs` | adapted |
| `crates/flow/src/attempts/settle.rs` | adapted |
| `crates/flow/src/attempts/words.rs` | verbatim |
| `crates/flow/src/automations.rs` | verbatim |
| `crates/flow/src/automations/command.rs` | renamed |
| `crates/flow/src/automations/condition.rs` | verbatim |
| `crates/flow/src/automations/cron.rs` | verbatim |
| `crates/flow/src/automations/events.rs` | verbatim |
| `crates/flow/src/automations/fire.rs` | verbatim |
| `crates/flow/src/automations/list.rs` | renamed |
| `crates/flow/src/automations/show.rs` | verbatim |
| `crates/flow/src/automations/tick.rs` | adapted |
| `crates/flow/src/automations/told.rs` | verbatim |
| `crates/flow/src/automations/triggers.rs` | verbatim |
| `crates/flow/src/board/keys.rs` | adapted |
| `crates/flow/src/board/remap.rs` | adapted |
| `crates/flow/src/delegate.rs` | verbatim |
| `crates/flow/src/delegate/config_lock.rs` | verbatim |
| `crates/flow/src/delegate/from.rs` | adapted |
| `crates/flow/src/delegate/jobs.rs` | adapted |
| `crates/flow/src/delegate/launch.rs` | adapted |
| `crates/flow/src/delegate/rules.rs` | verbatim |
| `crates/flow/src/delegate/superpowers.rs` | verbatim |
| `crates/flow/src/delegate/worktree.rs` | adapted |
| `crates/flow/src/finish.rs` | adapted |
| `crates/flow/src/finish/already.rs` | verbatim |
| `crates/flow/src/finish/auto_merge.rs` | adapted |
| `crates/flow/src/finish/chat.rs` | adapted |
| `crates/flow/src/finish/chat_only.rs` | adapted |
| `crates/flow/src/finish/check_again.rs` | renamed |
| `crates/flow/src/finish/check_run.rs` | renamed |
| `crates/flow/src/finish/commit.rs` | verbatim |
| `crates/flow/src/finish/line.rs` | verbatim |
| `crates/flow/src/finish/model_refused.rs` | adapted |
| `crates/flow/src/finish/pipeline.rs` | adapted |
| `crates/flow/src/finish/pipeline_end.rs` | adapted |
| `crates/flow/src/finish/pr_title.rs` | verbatim |
| `crates/flow/src/finish/recover_job.rs` | adapted |
| `crates/flow/src/finish/research.rs` | verbatim |
| `crates/flow/src/finish/restart.rs` | adapted |
| `crates/flow/src/finish/review.rs` | adapted |
| `crates/flow/src/finish/review_brief.rs` | verbatim |
| `crates/flow/src/finish/review_once.rs` | adapted |
| `crates/flow/src/finish/review_screen.rs` | adapted |
| `crates/flow/src/finish/shared.rs` | adapted |
| `crates/flow/src/finish/sync_job.rs` | adapted |
| `crates/flow/src/finish/turn_ended.rs` | adapted |
| `crates/flow/src/finish/waiting.rs` | verbatim |
| `crates/flow/src/flow/chat.rs` | verbatim |
| `crates/flow/src/flow/git.rs` | adapted |
| `crates/flow/src/flow/handled_turn.rs` | renamed |
| `crates/flow/src/flow/mod.rs` | adapted |
| `crates/flow/src/flow/pr_cli.rs` | adapted |
| `crates/flow/src/flow/send.rs` | adapted |
| `crates/flow/src/flow/talk.rs` | verbatim |
| `crates/flow/src/flow/task.rs` | adapted |
| `crates/flow/src/hook.rs` | adapted |
| `crates/flow/src/hook/lost.rs` | verbatim |
| `crates/flow/src/hook/reconcile.rs` | adapted |
| `crates/flow/src/housekeeping.rs` | adapted |
| `crates/flow/src/housekeeping/once.rs` | verbatim |
| `crates/flow/src/housekeeping/prs.rs` | adapted |
| `crates/flow/src/jobs.rs` | adapted |
| `crates/flow/src/keeper.rs` | adapted |
| `crates/flow/src/land.rs` | verbatim |
| `crates/flow/src/land/checks.rs` | adapted |
| `crates/flow/src/land/cleanup.rs` | adapted |
| `crates/flow/src/land/cleanup_ends.rs` | adapted |
| `crates/flow/src/land/closes.rs` | verbatim |
| `crates/flow/src/land/direct.rs` | renamed |
| `crates/flow/src/land/expected.rs` | verbatim |
| `crates/flow/src/land/in_use.rs` | adapted |
| `crates/flow/src/land/merge.rs` | adapted |
| `crates/flow/src/land/readable.rs` | verbatim |
| `crates/flow/src/land/triggers.rs` | renamed |
| `crates/flow/src/leftovers.rs` | adapted |
| `crates/flow/src/leftovers/builds.rs` | verbatim |
| `crates/flow/src/leftovers/ends.rs` | adapted |
| `crates/flow/src/leftovers/orphans.rs` | adapted |
| `crates/flow/src/leftovers/procs.rs` | adapted |
| `crates/flow/src/leftovers/room.rs` | adapted |
| `crates/flow/src/leftovers/sweep.rs` | adapted |
| `crates/flow/src/lib.rs` | adapted |
| `crates/flow/src/limits/mod.rs` | verbatim |
| `crates/flow/src/limits/reached.rs` | adapted |
| `crates/flow/src/limits/run.rs` | verbatim |
| `crates/flow/src/limits/shown.rs` | verbatim |
| `crates/flow/src/limits/spent.rs` | verbatim |
| `crates/flow/src/limits/tick.rs` | verbatim |
| `crates/flow/src/names.rs` | new |
| `crates/flow/src/notify.rs` | renamed |
| `crates/flow/src/plan.rs` | verbatim |
| `crates/flow/src/plan/build.rs` | adapted |
| `crates/flow/src/plan/lock.rs` | verbatim |
| `crates/flow/src/plan/presented.rs` | renamed |
| `crates/flow/src/plan/review.rs` | verbatim |
| `crates/flow/src/plan/untouched.rs` | verbatim |
| `crates/flow/src/plan/written.rs` | adapted |
| `crates/flow/src/remote.rs` | new |
| `crates/flow/src/runner.rs` | adapted |
| `crates/flow/src/runner/outside.rs` | verbatim |
| `crates/flow/src/shown/ink.rs` | verbatim |
| `crates/flow/src/shown/mod.rs` | verbatim |
| `crates/flow/src/shown/queue.rs` | adapted |
| `crates/flow/src/shown/review_words.rs` | verbatim |
| `crates/flow/src/shown/row_says.rs` | verbatim |
| `crates/flow/src/shown/states.rs` | verbatim |
| `crates/flow/src/shown/words.rs` | verbatim |
| `crates/flow/src/shown/wrap.rs` | verbatim |
| `crates/flow/src/state.rs` | verbatim |
| `crates/flow/src/status_kept.rs` | verbatim |
| `crates/flow/src/submit.rs` | adapted |
| `crates/flow/src/submit/give_up.rs` | adapted |
| `crates/flow/src/submit/unconfirmed.rs` | adapted |
| `crates/flow/src/sync.rs` | renamed |
| `crates/flow/src/sync/conflict.rs` | adapted |
| `crates/flow/src/sync/conflict_log.rs` | verbatim |
| `crates/flow/src/sync/merge_only.rs` | verbatim |
| `crates/flow/src/sync/probe.rs` | verbatim |
| `crates/flow/src/tabs.rs` | new |
| `crates/flow/src/turn.rs` | adapted |
| `scripts/check.sh` | adapted |
| `scripts/changed-tests.sh` | adapted (lines 34 and 36: `parent=sw` and `= sw` renamed to `tw`; carried for `tests/check_script_since.rs`, the Linux-only test of it) |
| `tests/agent_helpers.rs` | adapted |
| `tests/agent_omp.rs` | new |
| `tests/agent_kinds/skills_more.rs` | adapted |
| `tests/auto_merge.rs` | adapted |
| `tests/auto_merge_line.rs` | adapted |
| `tests/automations_condition.rs` | adapted |
| `tests/automations_firing.rs` | adapted |
| `tests/automations_triggers.rs` | adapted |
| `tests/check_again.rs` | adapted |
| `tests/check_progress.rs` | adapted |
| `tests/check_progress_rest.rs` | adapted |
| `tests/check_script_since.rs` | renamed |
| `tests/common/fixtures.rs` | adapted |
| `tests/common/gh.rs` | adapted |
| `tests/common/mod.rs` | adapted |
| `tests/common/opener.rs` | renamed |
| `tests/common/origin.rs` | verbatim |
| `tests/common/peer.rs` | new |
| `tests/common/pipe.rs` | adapted |
| `tests/common/procs.rs` | new |
| `tests/common/script.rs` | new |
| `tests/common/worktrees.rs` | adapted |
| `tests/detached_jobs.rs` | renamed |
| `tests/disk_space_kept.rs` | adapted |
| `tests/disk_space_sweep.rs` | adapted |
| `tests/endings.rs` | adapted |
| `tests/gate.rs` | renamed |
| `tests/gate_more.rs` | adapted |
| `tests/gate_rest.rs` | adapted |
| `tests/gate_rounds.rs` | adapted |
| `tests/github_templates.rs` | renamed |
| `tests/lifecycle.rs` | adapted |
| `tests/lifecycle/start_lost.rs` | adapted |
| `tests/limits.rs` | adapted |
| `tests/main.rs` | adapted |
| `tests/merge.rs` | adapted |
| `tests/merge_rest.rs` | adapted |
| `tests/plan_more.rs` | adapted |
| `tests/plan_untouched.rs` | adapted |
| `tests/platform_shell.rs` | renamed |
| `tests/pull_requests.rs` | adapted |
| `tests/pull_requests_actions_only.rs` | renamed |
| `tests/pull_requests_bb.rs` | renamed |
| `tests/pull_requests_checks.rs` | renamed |
| `tests/pull_requests_expected.rs` | renamed |
| `tests/pull_requests_merge.rs` | renamed |
| `tests/pull_requests_no_checks_permission.rs` | renamed |
| `tests/pull_requests_title.rs` | adapted |
| `tests/remerge.rs` | adapted |
| `tests/research_more.rs` | adapted |
| `tests/research_rest.rs` | adapted |
| `tests/store/cache.rs` | renamed |
| `tests/store_rest.rs` | renamed |
| `tests/sync.rs` | renamed |
| `tests/sync_behind.rs` | adapted |
| `tests/sync_many.rs` | renamed |
| `tests/sync_remote.rs` | adapted |
| `tests/talk_who.rs` | adapted |
| `tests/waiting_more.rs` | adapted |
| `tests/workspace_branch.rs` | adapted |
| `tests/workspace_from.rs` | adapted |
| `tests/workspace_from/push.rs` | adapted |
| `tests/after.rs` | adapted |
| `tests/after_more.rs` | adapted |
| `tests/after_queued.rs` | adapted |
| `tests/archive_repos.rs` | adapted |
| `tests/attempts.rs` | adapted |
| `tests/attempts_more.rs` | adapted |
| `tests/attempts_rest.rs` | adapted |
| `tests/attempts_settings.rs` | adapted |
| `tests/automations.rs` | adapted |
| `tests/automations_command.rs` | adapted |
| `tests/automations_keeper.rs` | adapted |
| `tests/automations_open.rs` | adapted |
| `tests/automations_rest.rs` | adapted |
| `tests/chat_only.rs` | adapted |
| `tests/chat_review.rs` | adapted |
| `tests/check_progress_run.rs` | adapted |
| `tests/cleanup_in_use.rs` | adapted |
| `tests/cleanup_in_use/procs.rs` | adapted |
| `tests/cleanup_late.rs` | adapted |
| `tests/cleanup_owed.rs` | adapted |
| `tests/cleanup_retry.rs` | adapted |
| `tests/cleanup_space.rs` | adapted |
| `tests/closing_note.rs` | adapted |
| `tests/disk_space.rs` | adapted |
| `tests/ended_late.rs` | adapted |
| `tests/finish_commit.rs` | adapted |
| `tests/flow/git_file.rs` | adapted |
| `tests/flow_more.rs` | adapted |
| `tests/housekeeping_once.rs` | adapted |
| `tests/lifecycle_more.rs` | adapted |
| `tests/lifecycle_stop.rs` | adapted |
| `tests/limits_more.rs` | adapted |
| `tests/limits_rest.rs` | adapted |
| `tests/limits_tokens.rs` | adapted |
| `tests/model_refused.rs` | adapted |
| `tests/plan.rs` | adapted |
| `tests/plan_rest.rs` | adapted |
| `tests/pull_requests_already.rs` | adapted |
| `tests/pull_requests_link.rs` | adapted |
| `tests/pull_requests_repo.rs` | adapted |
| `tests/push_timeout.rs` | adapted |
| `tests/rearm.rs` | adapted |
| `tests/rearm_stuck.rs` | adapted |
| `tests/research.rs` | adapted |
| `tests/research_setting.rs` | adapted |
| `tests/research_start.rs` | adapted |
| `tests/retry.rs` | adapted |
| `tests/retry_agent.rs` | adapted |
| `tests/review_timeout.rs` | adapted |
| `tests/settings.rs` | adapted |
| `tests/settings_more.rs` | adapted |
| `tests/start_together.rs` | adapted |
| `tests/store.rs` | adapted |
| `tests/submit.rs` | adapted |
| `tests/submit_more.rs` | adapted |
| `tests/submit_turns.rs` | adapted |
| `tests/sync_conflict.rs` | adapted |
| `tests/tabs.rs` | adapted |
| `tests/task_keys.rs` | adapted |
| `tests/task_keys_made.rs` | adapted |
| `tests/titles.rs` | adapted |
| `tests/turn_end.rs` | adapted |
| `tests/turns.rs` | adapted |
| `tests/waiting.rs` | adapted |
| `tests/notify.rs` | adapted (the bell half is `crates/board/src/board/update/tests.rs`, new) |
| `tests/cleanup_owned.rs` | new |
| `tests/workspace_start.rs` | adapted |

## v1.0.0 test files not in this repository

v1.0.0 has 280 `.rs` files under `tests/`. Of the 58 that contain no herdr references and are not present here, every one was triaged as excluded:

- Board UI (ratatui view, TUI harness, review kit, colours, rows, widths, layout): `board_*` files, `tests/board_list/pinned.rs`, `tests/board_rows/measured.rs`, `tests/review_kit/mod.rs`, `tests/task_numbers.rs`, `tests/task_numbers_rest.rs`, `tests/automations_place.rs`, `tests/helpers.rs`, `tests/fast.rs`. These need the excluded board view or harness, or a non-omp agent kind.
- Non-omp agent kinds: `tests/agent_kinds/codex_trust.rs`, `opencode_v2.rs`, `pi_sessions.rs`, `pi_trust.rs`, `skills.rs`, `tests/agent_versions.rs` (codex).
- Excluded modules: `tests/guard.rs` and `tests/guard_rest.rs` (docs), `tests/talk_commands.rs` (transcript readers, TUI, coordinator).
- `tests/limits_review.rs`: its tests use a claude reviewer and claude transcripts; the file was removed, and the second test was never carried.

Per-test drops inside carried files are recorded below.

## Tests ported and carried

Carried files (see the table for their status): `tests/endings.rs` (1 of 2 tests; the claude/codex/pi reader test dropped), `tests/github_templates.rs`, `tests/lifecycle.rs` and `tests/lifecycle/start_lost.rs` (one test dropped: cli::main), `tests/talk_who.rs` (one test dropped: TUI harness), `tests/workspace_branch.rs`, `tests/workspace_from.rs`, `tests/plan_untouched.rs`, `tests/plan_more.rs`, `tests/research_more.rs`, `tests/check_progress_rest.rs` (1 of 2), `tests/automations_triggers.rs` (1 of 2), `tests/agent_kinds/skills_more.rs` (1 of 2 omp tests), 17 earlier ported files (`pull_requests*`, `sync*`, `remerge`, `gate*`, `auto_merge`, `automations_firing`, `automations_condition`, `merge_rest`, `check_again`, `limits`, `detached_jobs`, `disk_space*`, `store_cache`, `waiting_more`, `platform_shell`, `store_rest`, `research_rest`, `agent_helpers`, `check_progress`, `gate_rounds`).

Per-test drops, with the reason:
- `tests/waiting_more.rs` `a_saved_conversation_says...`: claude, codex and pi transcripts.
- `tests/waiting_more.rs` `research_only_the_rules_say_how_to_wait...`: writes Claude-format transcript lines.
- `tests/research_rest.rs` `every_agent_is_told_a_report...`: cli and coordinator.
- `tests/automations_triggers.rs` `the_events_are_read_off_the_task...`: coordinator and extras.
- `tests/auto_merge.rs` `merge_by_yours_for_all_tasks...`: cli::main.
- `tests/gate_more.rs` `review_must_fix_is_major_by_default...`: cli::main.
- `tests/gate_rounds.rs` `review_rounds_0_is_the_manual_mode...`: sidebar entry.
- `tests/limits_review.rs` `reviewed_work_with_nothing_to_land...`: excluded reader.
- `tests/agent_kinds/skills_more.rs` `omp_offers_skills_as_skill_name...`: asserts omp reads claude skill folders (excluded kind).
- `tests/endings.rs` and `tests/talk_who.rs` drops: see the lists above.

## Known open problems

- The full uncapped `scripts/check.sh` takes about 20 minutes; the main test binary takes 1238 seconds. The reviewer's time budget per run is shorter; partitioned runs pass all main tests (460 at WNG-8).
- `tests/lifecycle::a_merge_conflict_...` passed in later runs but once failed with an empty blocked kind; the cause is not identified.
- The automation look throttle flake is fixed (see the behaviour change above). The full uncapped `scripts/check.sh` at 73ccb05 passed on Windows with 460 main tests (WNG-8) (the Unix-only `check_script_since` test is skipped there). On Linux (WSL, Linux-native copy of HEAD 6a65dfe) it passed with 186 main tests, 18 tw-core, 6 tw-flow and 7 tw-board unit tests, and `check: ok`.
- `tern-sdk` is pinned in `crates/core/Cargo.toml` and not imported by Rust code, so cargo's unused-dependency lint flags it.
- Build warnings remain (about 120, mostly unused imports in carried code).
- Linux: `cargo check --tests --target x86_64-unknown-linux-gnu` passes (type-check only). Linking and running on Linux is not verified here.
- `tw-board` update tests replace v1.0.0's TUI-harness tests (board_pending, board_landing, board_chat_esc, board_list_rest, all dropped with the harness). They are direct unit tests in `crates/board/src/board/update/tests.rs`: seven `update_*` tests that build a State, feed Key and Tick events through `update`, and assert selection, the pending confirm, the menu, and the closing hint. v1.0.0's only `crates/board` unit tests were in the excluded `board/textbox` and `board/view`.
- Behaviour change: `crates/flow/src/automations/tick.rs` keeps the automation look throttle per board home instead of one process-wide static. v1.0.0 has the same static; parallel tests in one process could suppress each other's look (flaky `automations_firing` early-merge case). For one board the behaviour is unchanged.
- Unit-test fix: `crates/flow/src/board/keys.rs` `names_and_presses` points its settings at a scratch home (the never_real guard refuses the real one).

- WNG-8 ported 65 more test files from v1.0.0 (the new rows above): after, attempts, automations, turn end and recovery, PR, check progress, clean-up, disk space, lifecycle, limits, delegation. Drops inside them (pane.process and worktree-removal ops Tern lacks, other agent kinds, TUI) are named in comments in each file. `tests/limits_review.rs` and `finish_missed` helper cases are still not ported.

## Doctor (WNG-10)

`crates/flow/src/doctor/` is Tern-native. Carried from v1.0.0 `flow/src/doctor/` and adapted: `agents.rs` (omp only; no herdr integration), `settings.rs`, `disk.rs`, `shell.rs`, `queue.rs` (renamed text, Tern session), `stale.rs` (the cache folder is `files::cache_dir`; adds a dead `serve.json`). New: `tern.rs` (Tern version, daemon, Windows normal/elevated daemons), `plugin.rs` (the package in Tern's plugins folder against this program: files, wire protocol, binary, home, load, serve), `home.rs` (this program, home not herdr-wingman's, task worktrees). Not carried: `program.rs` (launcher, PATH), `plugin.rs` (herdr plugin list), `codex.rs`. New in core: `sys::elevated` (token elevation on Windows, uid 0 on Unix). `tests/doctor.rs` and `tests/doctor_leftovers.rs` replace v1.0.0's `doctor.rs`, `doctor_leftovers.rs`; `doctor_settings.rs` is not ported (it exercises codex and claude models). The minimum Tern (`doctor::tern::MIN_TERN` = 1.0.1) is the oldest build the board was verified on (the window half needs `cx.hosts:send`, which 0.9.60 lacks); it is a pin, not a tested floor.
