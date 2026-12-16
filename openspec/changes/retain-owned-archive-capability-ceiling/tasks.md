## Implementation

- [x] Carry the checked ABI2 ceiling through both explicit Rust owned cold paths and watched offers.
- [x] Use one deterministic fixture for initial restriction, fail-before-initializer widening, and persistent narrowing.

## Validation

- [x] Run the exact Windows `owned_archive_once_and_watched_loads_refuse_runtime_ceiling_widening` witness.
- [x] Validate with `openspec validate retain-owned-archive-capability-ceiling --strict`.
