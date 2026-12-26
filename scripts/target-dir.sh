# Sourced by the scripts that build with cargo, from the repository root: `. scripts/target-dir.sh`. A CARGO_TARGET_DIR that
# is set is shared by every worktree that uses it, and cargo then reuses one worktree's build for another (its
# fingerprints are not keyed by worktree). So a set value becomes CARGO_TARGET_DIR/<worktree name>-<cksum of its path>:
# each worktree builds in its own folder. Unset, cargo already builds in the worktree's own target/, and nothing changes.
# Cleanup: target/ inside a worktree goes with it (the board's sweep reaches it). A folder under a set CARGO_TARGET_DIR is
# not swept: delete it by hand once its worktree is gone.
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
  # git-bash: a POSIX-form path (/c/...) is handed to cargo as is, and cargo writes to C:\c\... ; the mixed form (C:/...)
  # is one path for cargo and for these scripts.
  if command -v cygpath >/dev/null 2>&1; then CARGO_TARGET_DIR=$(cygpath -m "$CARGO_TARGET_DIR"); fi
  # A value already namespaced for this worktree (a script that calls another, or an exported shell) is kept as it is.
  own="$(basename "$PWD")-$(printf '%s' "$PWD" | cksum | cut -d' ' -f1)"
  case "$CARGO_TARGET_DIR" in */"$own") ;; *) CARGO_TARGET_DIR="$CARGO_TARGET_DIR/$own" ;; esac
  export CARGO_TARGET_DIR
fi
