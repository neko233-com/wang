## 1. Source implementation

- [x] Use a separate bounded Win64 entry and share ordinary CLI and ledger code.
- [x] Author small split-window and no-partial fixtures and document host staging.

## 2. Consolidated Windows verification

- [ ] Run the authored byte-window fixtures and explicit Win64 entry with the checked-in CSV, and compare normal CSV/YAML reports and exits.
- [ ] Check the exact ordinary module closure / native paths exclude the Win64-only syscall. Defer actual non-Windows targets until Windows sign-off.
- [ ] Record the qualified VM/native/profile and file-size refusal independently; do not infer AOT, archive or non-Windows support for the bounded entry.
