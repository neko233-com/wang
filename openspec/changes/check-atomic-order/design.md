## Baseline

On 0fe210b, both source VM and a fresh standalone PE accepted an acquire store, unknown-order CAS/store, and release load. The int64 became 47 and bool became true. The VM used SeqCst regardless of order; native took a process-wide guard, except bool loads which were plain reads.

## Design

- Reuse the existing process-local handle table and allocation gate. Windows payload cells are aligned C11 atomics; lookup publishes the initialized cell and operations do not take the allocation gate. Both bool and int64 use the same aligned width with separate handle kinds.
- A narrowly scoped Windows Cranelift helper relays the exact string, even CAS operand four, without changing the legacy generic syscall or POSIX native bridge. Validation is at the runtime boundary so it covers dynamic orders and raw Sys calls.
- MSVC 14.44 compiles this translation unit with /std:c11 /experimental:c11atomics, using the existing asset and hosted MSVC paths. A probe showed direct x64 MOV and XCHG stores, locked XADD/CMPXCHG, and no new atomic DLL imports. Architecture-specific stronger instructions are permitted.
- The source VM uses Rust atomic orderings and derives failure ordering without weakening acquisition. Order errors are non-mutating InvalidArgument envelopes; public wrappers retain their existing panic behavior. A default argument is not added.

## Evidence

Check all eight entry points against all five names and malformed inputs, plus exact error envelope/no mutation, side-effecting fourth CAS operand, concurrent release/acquire publication, and actual standalone PE execution. Existing hosted POSIX native behavior is not changed or newly verified.
