## ADDED Requirements

### Requirement: Embed rejects impossible sized input layouts

Its shared UTF-8 name, archive-byte, argument-vector and string-value adapters
MUST reject nonempty counted input whose byte extent or
end address is not representable, or whose pointer does not meet the element
alignment, before constructing a slice. The caller MUST still supply one
readable allocation for any accepted nonempty input.

#### Scenario: A counted layout cannot form a slice

- **WHEN** an argument-vector count overflows its element extent, a counted
  extent exceeds the representable slice limit, or an address is misaligned
- **THEN** validation reports the existing invalid-input status without
  constructing a slice or dereferencing that input

#### Scenario: Empty and terminated inputs retain their established semantics

- **WHEN** the caller supplies an allowed empty input, a zero-length name
  with a terminating NUL, or valid counted UTF-8 including an embedded NUL
- **THEN** the original per-input empty, termination and UTF-8 conventions
  remain unchanged
