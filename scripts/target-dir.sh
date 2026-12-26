# Sourced by the scripts that build with cargo, from the repository root: `. scripts/target-dir.sh`. A CARGO_TARGET_DIR that
# is set is shared by every worktree that uses it, and cargo then reuses one worktree's build for another (its
# fingerprints are not keyed by worktree). So a set value becomes CARGO_TARGET_DIR/<worktree name>-<cksum of its path>:
# each worktree builds in its own folder. Unset, cargo already builds in the worktree's own target/, and nothing changes.
# Cleanup: target/ inside a worktree goes with it (the board's sweep reaches it). A folder under a set CARGO_TARGET_DIR is
# not swept: delete it by hand once its worktree is gone.
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
  CARGO_TARGET_DIR="$CARGO_TARGET_DIR/$(basename "$PWD")-$(printf '%s' "$PWD" | cksum | cut -d' ' -f1)"
  export CARGO_TARGET_DIR
fi
