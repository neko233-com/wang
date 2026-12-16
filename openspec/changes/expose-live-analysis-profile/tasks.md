## Implementation

- [x] Expose completed samples from the current run-owned profiler without extending its ownership.
- [x] Keep terminal rows independent and add a deterministic checked VM fixture.

## Validation

- [x] Run the focused Windows `runtime_analysis_profile` fixture.
- [x] Validate with `openspec validate expose-live-analysis-profile --strict`.
