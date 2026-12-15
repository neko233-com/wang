## 1. Implementation

- [x] 1.1 Preserve ordinary archive validation and share single-run JSONL output.
- [x] 1.2 Specify known and unknown locations, application stderr and exit semantics.
- [x] 1.3 Add a bounded Windows integration fixture with source, archive and native controls.

## 2. Verification

- [ ] 2.1 Check zero recoverable payloads, skipped effects and nested owner restoration on ordinary returns.
- [ ] 2.2 Check JSONL open, initialization and nested failure outcomes, status passthrough and the default banner against a fresh archive.
- [ ] 2.3 Verify source and one new PE control, bounded process ownership, artifacts and strict change/spec validation.
