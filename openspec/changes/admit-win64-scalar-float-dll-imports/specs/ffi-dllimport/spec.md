## ADDED Requirements

### Requirement: Win64 scalar float DLL imports

The Windows x64 MSVC VM SHALL admit checked DLL calls with zero or one
argument whose slots are signed integer, unsigned integer, pointer,
binary32 or binary64, with the same result slots or void. It MUST validate
the target-scoped shape and the actual argument before consulting the
provider. Calls MUST use the declared ABI width and exact arity.

#### Scenario: Distinct widths through one owned export bank

- **WHEN** admitted calls read signed zero from separate C float and double exports, pass a binary32 sample to a double result, and pass the next binary64 value above one to a float result
- **THEN** the ordinary Windows source VM, cold ABI2 VM and native executable produce the same checked observations without changing pointer ownership or a C calling convention
- **AND** the VM passes and receives binary32 natively before widening into its internal value representation

#### Scenario: Rejected slots do not consult a provider

- **WHEN** the call has a floating slot on a different VM target or a non-Float runtime value in a floating slot
- **THEN** the VM refuses before resolving the library or export
- **AND** the raw pointer path, native positional adapter, and bare embedding callback protocol are unchanged

Multiple arguments are outside this zero/one scope. The separate
`admit-win64-numeric-pair-dll-imports` requirement permits only its exact
two-argument shape.
