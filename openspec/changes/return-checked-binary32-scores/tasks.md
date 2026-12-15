## 1. Implement

- [x] Admit the single checked binary32 score shape without changing original scalar or owning-temporary admission.
- [x] Compare the active arm in the VM and Win64 AOT and preserve the previous `dot_bits` interface.

## 2. Verify on Windows x64

- [ ] Run only the selected binary32 Result checker/IR cases and one existing Float Option compatibility case in the scoped Rust gate.
- [ ] Compare the exact score fixture on source VM, archive-only ABI2, and a new default standalone no-plugin PE.
- [ ] Validate the dedicated change and canonical language-core requirement.
