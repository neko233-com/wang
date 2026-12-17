## Source

- [x] Prepare the exact numeric pair after validation and before the provider.
- [x] Keep scalar, raw, callback and native paths separate; add inert provider and ordinary hot rollback cases.
- [x] Author one tiny Win64 C/Wang fixture and record the staged validation plan.

## Windows evidence

- [ ] Run `ffi::vm_import::tests::win64_numeric_pair_slots_finish_admission_before_the_provider` and `hot_numeric_pair_refuses_before_binding_and_preserves_the_generation`.
- [ ] Use the [owned fixture](../../../tests/fixtures/win64-numeric-pair-dll.md) for exact source VM, source-free ABI2 and standalone PE behavior; measure the matched CLI/PE imports and code-size delta, confirm bounded cleanup.
- [ ] Strictly validate this change and its FFI spec dependencies. Do not mark C03 or platform production sign-off from this slice.
