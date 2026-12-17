## Source

- [x] Admit only proved immutable Arena aliases on ordinary Win64.
- [x] Add allocation-free native retain and reuse lexical release.
- [x] Add a bounded allocator test mode, a tiny Wang parity fixture, and native codegen refusal checks for out-of-scope forms.

## Windows evidence

- [ ] Rebuild and independently verify the exact normal Types source marker and existing `wang_ownership` function; preserve unrelated ordinary runtime roles.
- [ ] Run the exact AOT source selector `local_arena::tests::immutable_local_arena_copies_lower_without_admitting_other_handle_paths` and the checked ended-frame receiver control.
- [ ] Run only the `aliases` C fixture mode and the same tiny Wang source, isolated ABI2 and PE as specified in the [runbook](../../../tests/fixtures/arena-local-strong-copy.md). Strictly validate this OpenSpec change. Do not close C01 or a platform gate.
