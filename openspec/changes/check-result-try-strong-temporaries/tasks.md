## 1. Scoped proof

- [x] Reproduce the exact baseline reference-count divergence.
- [x] Prove direct scalar-only borrowing and release only proven temporaries before the existing Result edge.

## 2. Evidence

- [x] Verify successful/error returns, lifetime counts/order and unproved calls plus binding-first rewrite.
- [x] Run affected Windows unit/VM/archive/default PE checks and strict spec validation.
