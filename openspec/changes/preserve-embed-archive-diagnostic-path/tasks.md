## Implementation

- [x] Route typed checked diagnostics to the existing Embed reporter without changing legacy text.
- [x] Add focused checks for member path, unlocated metadata errors, preserved generation/handle, and accepted initialization.

## Validation

- [ ] Run the exact Windows `embed_archive_reports_checked_member_path_before_cold_or_hot_installation` fixture.
- [ ] Validate with `openspec validate preserve-embed-archive-diagnostic-path --strict`.
