## 1. Audit and checker

- [x] Verify local declarations require initializers and literal constructors check every declared field, including each match arm.
- [x] Reproduce ordinary-check acceptance followed by VM failure for a bare memview global.
- [x] Reject non-defaultable handle globals at the shared checker and keep existing class/enum rules.

## 2. Evidence

- [x] Add source-span and preserved-default regression tests; document the scope.
- [x] Verify the Windows CLI, VM, Cranelift and strict OpenSpec delta.
