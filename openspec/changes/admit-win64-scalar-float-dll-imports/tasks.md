## Source

- [x] Add the Win64-only VM dispatch for exact binary32/binary64 low-arity imports.
- [x] Author inert-provider controls and the held local C/Wang fixture.
- [x] Reconcile the active FFI specification and W152 negative oracle without changing its historical receipt.

## Windows evidence

- [ ] Run the exact `ffi::vm_import::tests::` group and the existing mixed-arity refusal.
- [ ] Measure one locally authored C DLL and compare source VM, cold ABI2 and standalone native, as specified in the [fixture runbook](../../../tests/fixtures/win64-scalar-float-dll.md).
- [ ] Run `openspec validate admit-win64-scalar-float-dll-imports --strict --no-interactive` and validate the affected FFI spec.
