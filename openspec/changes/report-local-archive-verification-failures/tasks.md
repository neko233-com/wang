## Implementation

- [x] Preserve typed reference diagnostics through the original comparison.
- [x] Add failure fields only to the explicit unverified JSON report.
- [x] Add one Win64 integration with five bounded invocations and fixture file assertions.

## Verification

- [ ] Run only `cargo test --locked --offline -j 2 -p wang-cli --test verify_lib_diagnostics -- --exact --test-threads=1 verify_lib_reports_reference_spans_without_decoding_or_writing_the_candidate` with the normal owned Job guard.
- [ ] Validate the dedicated change and canonical packaging spec at approved source pins.
