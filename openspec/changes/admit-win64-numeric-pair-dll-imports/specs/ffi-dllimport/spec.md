## ADDED Requirements

### Requirement: Win64 numeric pair typed DLL calls

The ordinary Windows x64 MSVC VM SHALL admit a checked fixed two-argument
typed DLL call when both arguments are int32, uint32, int64, uint64,
float32 or float64 and the result is one of those types or void.
It MUST check the supported signature, actual count and both actual
values before resolving the library or export. The call MUST use the
declared order, widths and return type without padded arguments.

#### Scenario: Mixed positional calls retain exact value classes

- **WHEN** a committed call passes integer and floating values in either order through the permitted two-slot shape
- **THEN** ordinary source VM and cold ABI2 VM use the specified positional scalar ABI and match the native adapter on the same export
- **AND** binary32 uses the f32 slot before widening, high uint64 values retain their bits, and a void export is called through a void result prototype

#### Scenario: Refuse before lookup

- **WHEN** a two-argument form has an unsupported slot or result, either supplied value is incompatible, or the call is not permitted by the ordinary VM's publication phase
- **THEN** do not resolve the library or export, and preserve the existing refusal boundary
- **AND** zero/one-argument behavior, pointer/host callback paths and native lowering are unchanged
