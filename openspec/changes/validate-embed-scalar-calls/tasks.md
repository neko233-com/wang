## 1. Implementation

- [x] 1.1 Match checked function arity, scalar channels and integer widths; round float32 before dispatch.
- [x] 1.2 Retain existing non-scalar admission rules, diagnostics, output ownership and ABI layout. Document the caller contract.
- [x] 1.3 Add focused valid and refused calls in the Rust integration target and standalone C11 host.

## 2. Windows acceptance

- [ ] 2.1 Run the bounded `wang-embed --test scalar_calls` group on the candidate.
- [ ] 2.2 Verify the standalone `tests/embed-scalar-abi.c` host with the same candidate's ABI header, DLL and import library. Record actual process results, independently of the Rust group.
