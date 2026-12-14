## 1. Implementation

- [x] 1.1 Specify canonical byte codecs, diagnostics and module boundaries.
- [x] 1.2 Embed the Wang source, update inventories and document the inventory label example.
- [x] 1.3 Add independent vectors, binary windows, failure cases, bounds and policy/archive coverage.

## 2. Consolidated verification

- [ ] 2.1 Follow the [current plan](../../../PLAN.md): validate the spec strictly, run the relevant Rust and Wang tests, and compare byte vectors on Windows in the source VM, Cranelift executable and cold archive without the source tree. Reserve other platform gates for after Windows acceptance.
