## Implementation

- [x] Check the three signatures and preserve ordinary by-value operands and Simd policy.
- [x] Lower one signed vector predicate, whole-lane select and compact nonzero reduction in VM and native.
- [x] Add a healthy fixture, pure checked-source assertions and a true COFF/CLIF structure assertion.

## Focused verification

- [ ] Run the three exact core tests and the isolated Win64 object assertion once.
- [ ] Run one healthy fixture through source VM, source-free ABI 2 and the native Win64 PE using one default CLI.
- [ ] Validate this change and the canonical type-system-generics once; deduplicate the canonical spec if shared.
