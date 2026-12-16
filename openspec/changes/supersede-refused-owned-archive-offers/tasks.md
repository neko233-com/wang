## Implementation

- [x] Preserve complete rejected image evidence through the real native Rust owner watcher.
- [x] Verify partial observation, pending retirement, and successful recovery in one deterministic fixture.

## Validation

- [x] Run the exact Windows `owned_archive_watch_withdraws_a_stale_offer_only_after_complete_refusal` fixture.
- [x] Validate with `openspec validate supersede-refused-owned-archive-offers --strict`.
