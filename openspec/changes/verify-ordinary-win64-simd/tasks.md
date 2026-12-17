## Source

- [x] Apply concrete full-window buffer and offset checks with no new public API.
- [x] Add one bounded ordinary Win64 fixture, exact checker/VM probes, and native structural checks for its register kernels and full-store guard.

## Windows evidence

- [ ] Verify the exact checked source, layout, typed failure and native structural tests.
- [ ] Follow the [Windows SIMD bounded verification](../../../tests/fixtures/simd-windows-contract.md) in one staged local matrix: real source VM, source-free ABI2, stock PE and only the named bounded failures.
- [ ] Strictly validate this change and publish the actual evidence, separately from other platforms or a formal PLAN signoff.
