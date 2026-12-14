## 1. Contract and implementation

- [x] Reproduce the safe source VM versus native type mismatch at a fixed checkout.
- [x] Retain one existing backing control block with the checked local Rc capability in the VM.
- [x] Keep transport and C value boundaries closed.

## 2. Evidence

- [x] Check backing identity and transport in a focused Rust test.
- [x] Verify checked live and expired paths against the VM, archive, and actual Windows x64 native output.
- [x] Document unchanged source, runtime, and ABI boundaries.
