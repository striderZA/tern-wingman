# How work gets done: task to review and merge

```mermaid
flowchart LR
  A[task added] --> B[worktree + branch + omp tab]
  B --> C[agent works]
  C --> D[commit, merge main in]
  D --> E[repo check]
  E -->|fails| C
  E --> F[draft pull request]
  F --> G[reviewer agent]
  G -->|findings| C
  G --> H[ready to approve]
  H -->|Ctrl+L| I[merge, clean up]
```

## Start

A task starts when you delegate it (`Ctrl+S`, `delegate`, or the Coordinator) and a slot is free (`board.agents`). The board makes a worktree from `workspace.from` (default `main`, fetched first) on a branch named by `workspace.branch` (default `tw/{n}-{slug}`), runs `workspace.setup` if set, copies `workspace.include` files, and opens omp in a new Tern tab with the task and the board's rules. A task can wait for others with `--after`. Your own checkout is not used.

The agent reports through `tern-wingman report` and a turn-end hook the board adds to its own omp launch (`-e`); your omp configuration is not changed.

## Finish

When the agent ends a turn with a summary, the board:

1. commits the work and merges main into the branch (`merge.sync`: `always`, or `approve` to sync only before review and after your yes);
2. runs `check.command` (up to `check.timeout`, default 15m). A failure goes back to the agent;
3. pushes and opens a **draft** pull request when there is an `origin` and `merge.pr` is on (the default; through `gh`, or `bb` with `repo.cli bb`);
4. has a reviewer agent review it (`review.when` default `repos`; `review.rounds` default 3 automatic rounds). Findings go back to the agent; the check runs again;
5. waits for the pull request's GitHub checks (`merge.checks github`, the default).

A conflict, failed check or failed review is sent to the agent as it is; when the rounds are used up, it waits for you (`needs you`). `Ctrl+R` / `fix` / `retry` send it back by hand.

## Approve and merge

Passing work waits as `ready to approve`. `Ctrl+L` (or `approve <id>`) merges it, at the commit that was reviewed, by `merge.method` (default `squash`). A failed review or failed GitHub check is not merged by a plain yes; `approve <id> --anyway` does. With `merge.by itself` the board merges as soon as review and checks pass and nothing conflicts.

With `merge.pr` off and an `origin`, a task started from the remote's main (the default `workspace.from main`) is pushed to that branch, and the board reports done only after the landed commit is verified on it. `workspace.from here` or a repo with no `origin` merges into your local checkout instead. If the push fails or the commit is not on the remote branch, the task stays waiting with what happened; approving again retries without merging twice.

Afterwards a done task's worktree and branch are removed (`workspace.cleanup`, default on); unsaved or unmerged work stays on disk. `tern-wingman sweep --dry` says what leftovers can go.

## What is verified

On a real Tern (see [checked-on-tern.md](../checked-on-tern.md)): worktree and tab per task, concurrency, finish line and landing, plan first, token limits, attempts, scheduled automations, and a GitHub pull request with review and squash merge. Covered by tests only, not run live: `Ctrl+R` and `Ctrl+L` on the board, waiting on GitHub Actions checks, `limit.time`, `--after` dependencies, blocked/permission/auth reports. Attempt tabs keep the task title rather than "Agent A".

## Variations

- **Plan first:** `plan.approve you` — the agent writes a plan, the task waits, `approve` starts the build; `tell <id> <words>` sends the plan back.
- **Attempts:** `attempts.by 3` — several attempts at once; you pick one (`pick`, or `Ctrl+L`) or a reviewer does (`attempts.pick`).
- **Research only** (`--research`): nothing in the repo changes; the result is a report. **Chat only** (`--chat`): a conversation that ends when you say `finish <id>`.
- **Limits:** `limit.time`, `limit.tokens`; the task stops at the limit and `retry` continues.
