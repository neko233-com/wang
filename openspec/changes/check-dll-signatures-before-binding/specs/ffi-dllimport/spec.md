## ADDED Requirements

### Requirement: Checked library declarations before any lookup

For a library-bound declaration the checker SHALL admit only concrete signed
or unsigned integer, floating-point and ptr parameters, the same result
types or void, at most fourteen parameters and at most eight floating-point
parameters. The interpreter and native adapter MUST recheck this contract
before binding. A by-value buffer is not a pointer declaration.

#### Scenario: Unused import outside the signature contract

- **WHEN** an otherwise valid library block contains a declaration with an unsupported slot or excess parameters
- **THEN** checking MUST fail without resolving any symbol, even if no function calls it
- **AND** absent a more specific existing diagnostic, E_FFI_SIGNATURE identifies the unsupported or first excess type

#### Scenario: An import declares type variables

- **WHEN** a library declaration is generic even though it has only scalar slots
- **THEN** checking MUST reject the declaration rather than assuming one erased calling convention

#### Scenario: A supported buffer argument

- **WHEN** a Wang buffer or view binds to a declared ptr parameter
- **THEN** the declaration remains eligible; this does not admit returning a buffer by value or transfer its ownership

### Requirement: VM import capability before binding

Zero or one integer or ptr argument, with integer, ptr or void results,
remains eligible for a VM call to a typed DLL import. Only Windows x64 MSVC
adds the float slots specified by `admit-win64-scalar-float-dll-imports` and
the fixed numeric pairs specified by `admit-win64-numeric-pair-dll-imports`.
The VM MUST NOT bind a library or resolve a symbol for other shapes, even
for a valid declaration. The native positional ABI adapter is not subject
to this VM restriction.

#### Scenario: Valid declaration exceeds VM support

- **WHEN** a VM import exceeds its VM's admitted arity or slot types, including a non-Win64-MSVC import with a floating-point parameter or result
- **THEN** the VM reports E_FFI_VM_ABI on that declaration before any library lookup
- **AND** the declaration remains eligible for separate native ABI checks

#### Scenario: Supported import

- **WHEN** a VM import with zero or one integer or ptr argument and integer, ptr or void result is admitted
- **THEN** the call uses the declared arity and widths and a void export is not called through an integer-return prototype
