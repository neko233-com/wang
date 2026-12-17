## Source

- [x] Attach explicit Win64 writer/reader commands without changing V2 defaults.
- [x] Author canonical-input and CLI shape tests plus a tiny A/B and corruption acceptance fixture.

## Local Windows evidence

- [ ] Run strict OpenSpec validation for this change and the focused `striped_` Rust tests.
- [ ] Run the [tiny two-file fixture](../../../docs/resource-pack.md#tiny-two-file-ab-acceptance-fixture) on the matching CLI; verify exact exit/stdout, when errors are emitted and cleanup.
- [ ] Record this as a bounded ordinary Windows capability, not D08 or platform production sign-off.
