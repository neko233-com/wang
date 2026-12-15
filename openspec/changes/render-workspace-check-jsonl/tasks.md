## 1. Implementation

- [x] Reuse the existing diagnostic renderer and the workspace traversal, keeping text reporting separate.
- [x] Write a bounded checked-only integration fixture for located, member setup and workspace discovery failures.

## 2. Verification

- [ ] Run only the dedicated Windows CLI integration target on the same candidate.
- [x] Validate the dedicated tooling-lsp change strictly.

The same-stock direct CLI controls are recorded below; the Cargo integration target itself was not run.

See the [W79 local evidence](../../../docs/windows-w79-validation.md) for exact measured scope and receipts.
