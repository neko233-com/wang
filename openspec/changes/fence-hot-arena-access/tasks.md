## Implementation and Verification

- [x] Fence uncommitted access at canonical VM Arena and ArenaRef dispatch.
- [ ] Verify exact weak ownership, lifetime and admission without running a destructive replacement.
- [ ] Verify a checked ABI2 replacement that uses a fresh arena, observes the retained length, and preserves the old frame for ordinary committed calls.
- [ ] Validate the focused OpenSpec change.
