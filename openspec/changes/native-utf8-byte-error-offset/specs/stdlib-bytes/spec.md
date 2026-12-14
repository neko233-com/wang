## ADDED Requirements

### Requirement: Strict byte-to-string sequence offsets

`bytes.AsString()` and `memview.AsString()` MUST reject invalid UTF-8 with the byte offset of the first malformed sequence's start, measured from the beginning of the converted buffer or view. They MUST NOT return a replacement string or share mutable storage with a successful string result.

#### Scenario: Cut leaves an incomplete scalar after NUL

- **WHEN** the converted window has bytes 00 F0 9F 98 and the parent buffer starts earlier
- **THEN** both the VM and the default Windows x64 PE report `bytes.as_string: invalid UTF-8 at byte 1`, with no value produced.

#### Scenario: Valid input includes NUL and combining characters

- **WHEN** bytes or a view hold valid UTF-8 with combining characters and NUL
- **THEN** the resulting string keeps those exact bytes. Later mutation of the input cannot change it.
