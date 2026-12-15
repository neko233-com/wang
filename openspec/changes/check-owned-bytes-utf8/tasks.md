## Implementation and evidence

- [x] Add checker and borrowed VM status source; switch the Windows inventory consumer.
- [x] Add focused checker, capability, VM value, and consumer edge-case test sources.
- [ ] Qualify VM status and unchanged string-conversion behavior with focused local tests.
- [ ] Qualify the separate Win64 native op15, including an actual default no-plugin PE run.
- [ ] Run the Windows inventory acceptance gate with exact-limit and rejected inputs.
- [ ] Measure the exact-limit two-file Windows VM run separately, on byte-identical fixtures and with verified output and process cleanup.

The source checkmarks do not certify any runtime, native, performance, or other-platform result.
