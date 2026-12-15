## ADDED Requirements

### Requirement: Restricted lexical read windows over packed binary32

An explicitly typed `PackedRead<float32>` bound by immutable `let` with `owner.ReadSpan(start, count)` in a nested local block SHALL be a non-escaping read-only window of the exact checked owner. Only one window of that owner may be live. Neither this value nor a raw view of its storage is available to the generic runtime.

#### Scenario: Logical element bounds
- **WHEN** creating a window on a current length N
- **THEN** start and count are signed int32 element counts, evaluated once in that order before validating `0 <= start <= N` and `0 <= count <= N - start`
- **AND** Len returns count, Get uses a relative checked index, and a zero-count window at the end is valid without a lane read

#### Scenario: Preserve the checked owner's exclusivity
- **WHEN** this block or a nested block uses the owner or one of its ordinary aliases
- **THEN** Len, Capacity and Get remain available but both Set and TryPush are rejected until lexical exit, even if appending would not grow
- **AND** leaving by falling through, return or loop jump ends the loan; an independent function's privately created owner is unaffected

#### Scenario: Views never become values
- **WHEN** the window is assigned, passed, returned, cast, stored, used as a byte buffer, or crosses an asynchronous boundary
- **THEN** the compiler refuses it rather than materializing a reference or generic object; read Get returns an ordinary binary32 scalar copy
