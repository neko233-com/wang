## Implementation

- [x] Finalize one-shot JSON analysis when checked cold initialization fails at runtime.
- [x] Add focused successful and failed real CLI cases.

## Validation

- [x] Run both Windows support fixtures directly through the fresh normal CLI; do not repeat via the Rust wrapper.
- [x] Validate with `openspec validate report-analysis-initializer-failure --strict`.
