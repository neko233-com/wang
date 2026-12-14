## 1. Implementation

- [x] 1.1 Match checked function arity, scalar channels and integer widths; round float32 before dispatch.
- [x] 1.2 Retain existing non-scalar admission rules, diagnostics, output ownership and ABI layout. Document the caller contract.
- [x] 1.3 Add focused valid and refused calls in the Rust integration target and standalone C11 host.

## 2. Windows acceptance

- [x] 2.1 Run the bounded `wang-embed --test scalar_calls` group on the candidate.
- [x] 2.2 Verify the standalone `tests/embed-scalar-abi.c` host with the same candidate's ABI header, DLL and import library. Record actual process results, independently of the Rust group.

Foshan Windows x64: all 4 Rust public API cases pass; actual C11 host /utf-8 /W4 /WX passed against DLL 1C8ABB8B0E923CB34AC94ADD6768BC5701E10BA38BC896A30D7FF55B0468CBCD, PID 86788 exit 0, exactly embed scalar calls: ok. No old out-of-contract invocation ran and no owned process remained.
