## ADDED Requirements

### Requirement: Exact signed and unsigned checked 32-bit packed lanes

The existing local packed owner and lexical-window operations SHALL support exactly `float32`, `int32`, and `uint32`. The integer owners are initialized explicitly with `List.NewPackedInt32` or `List.NewPackedUInt32`. All use the existing count prefix and four-byte lane geometry, but aliases, windows and cross-owner copies MUST preserve the exact owner element identity.

#### Scenario: Carry the checked scalar as one raw word
- **WHEN** a checked integer lane is written or added
- **THEN** it stores one exact little-endian 32-bit word, and reading it sign-extends an int32 or zero-extends a uint32 without any floating conversion
- **AND** existing float32 canonicalization and raw window copy semantics remain unchanged

#### Scenario: Share the owner and lifetime budget across types
- **WHEN** a synchronous function creates differently typed packed owners
- **THEN** the total number of owners never exceeds two, a checked alias follows growth of its birth owner, and a live loan forbids mutating or growing that owner via any alias
- **AND** an independent owner can grow without invalidating the live loan; a refused growth or copy leaves all existing words and extents unchanged

#### Scenario: Keep loans and copies nominal
- **WHEN** a caller requests a mixed-type alias, span, or `CopyFrom`, or tries to retain a packed owner or window as an ordinary value or across suspension
- **THEN** the checker refuses it rather than reinterpreting its bits, extending its lifetime, or widening an execution boundary
