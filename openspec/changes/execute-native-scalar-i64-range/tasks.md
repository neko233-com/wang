## 1. Implementation

- [x] 1.1 Preflight the single signed range and route other shapes without emitting graph instructions.
- [x] 1.2 Lower the existing range CFG and keep the original native body-edge cancellation exit.
- [x] 1.3 Add real compiler route, fallback and finite VM-dispatch fixture assertions.

## 2. Targeted Windows verification

- [ ] 2.1 Run the three exact `native_scalar_i64_range_` checks with a reserved, bounded Cargo gate.
- [ ] 2.2 Verify identical healthy output from source, independently cold ABI 2, and a freshly self-linked default Win64 PE.
- [ ] 2.3 Validate the scoped change and synchronized foundation spec after measured evidence.
