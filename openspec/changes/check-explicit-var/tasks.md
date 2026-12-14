## 1. Explicit mutable parameter mode

- [x] Carry checked parameter indices through signatures, direct calls and symbol queries.
- [x] Prove a temporary exclusive reservation and forbid escaping the annotation.
- [x] Keep the caller's handle live in VM and Cranelift and prevent unverified entry.
- [x] Verify ordered actuals, exceptional cleanup, CLI/editor parsing and both backends.
