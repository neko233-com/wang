## Implementation and evidence

- [x] Add checker and borrowed VM status source; switch the Windows inventory consumer.
- [x] Add focused checker, capability, VM value, and consumer edge-case test sources.
- [x] Qualify checked VM status, owned operand and capability admission; the valid-string consumer and invalid-status refusal ran separately.
- [x] Qualify the separate Win64 native op15, including an actual default no-plugin PE run.
- [x] Run the Windows inventory acceptance gate with exact-limit and rejected inputs.
- [x] Measure the exact-limit two-file Windows VM run separately, on byte-identical fixtures and with verified output and process cleanup.

Scope and real receipts: docs/windows-w101-validation.md. The Windows evidence is not cross-platform sign-off and does not rerun the existing string conversion suite.
