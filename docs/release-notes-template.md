# Release notes format

Every public release body has these sections, in this order. `sh scripts/release-notes.sh X.Y.Z` writes the draft: New, Fixes,
Other changes, the rollback command and the changelog link come from merged pull requests (conventional-commit subjects: `feat:` → New,
`fix:` → Fixes, everything else → Other changes); the rest is written by the maintainer. Use "None." / "None known." rather than dropping a section.

```markdown
## Highlights
2-4 sentences or bullets on what a user gains.

## New
* <feat subject> (#N)

## Fixes
* <fix subject> (#N)

## Other changes
* <docs, build, refactor subjects> (#N)

## Compatibility
Platforms (Windows x64, Linux x64); Tern and omp versions checked with; any changed setting, file, or wire protocol.
Say "No incompatible changes." when so.

## Upgrade and rollback
Upgrade: `tern-wingman update`. Roll back: `tern-wingman update --to <previous>`. Add a manual step only if one exists.

## Known issues
Open problems with a workaround, or "None known."

## Assets
Archive contents and the `SHA256SUMS` note.

**Full changelog**: https://github.com/<owner>/<repo>/compare/<previous-tag>...vX.Y.Z
```

Write pull request titles as the line a user should read: the draft uses them verbatim.
