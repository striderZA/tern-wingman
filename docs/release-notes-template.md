# Release notes format

The canonical template is the output of `sh scripts/release-notes.sh X.Y.Z`; it is the only copy of the section skeleton.
Sections, in order: Highlights, New, Fixes, Other changes, Compatibility, Upgrade and rollback, Known issues, Assets, and a
Full changelog compare link.

- New, Fixes, Other changes, the rollback command and the compare link are generated from merged pull requests since the previous tag
  (`feat:` → New, `fix:` → Fixes, everything else → Other changes). Write pull request titles as the line a user should read.
- Highlights, Compatibility (platforms, Tern and omp versions checked with, changed settings/files/protocol, or "No incompatible changes.")
  and Known issues (problem plus workaround, or "None known.") are written by the maintainer; delete the placeholder comments.
- Keep every section; write "None." rather than dropping one.
