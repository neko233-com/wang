## Implementation and Verification

- [x] Fence uncommitted access at canonical VM Arena and ArenaRef dispatch.
- [x] Verify exact weak ownership, lifetime and admission without running a destructive replacement.
- [x] Verify a checked ABI2 replacement that uses a fresh arena, observes the retained length, and preserves the old frame for ordinary committed calls.
- [x] Validate the focused OpenSpec change.

See the [W78 local evidence](../../../docs/windows-w78-validation.md) for exact measured scope and receipts.
