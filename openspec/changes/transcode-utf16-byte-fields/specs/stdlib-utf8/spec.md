## ADDED Requirements

### Requirement: Explicit byte field transcoding

Pure Wang utf8 MUST expose `to_utf16_le`, `to_utf16_be`, `from_utf16_le`, `from_utf16_be` with `(data: bytes, offset: int32, length: int32, max_bytes: int32) -> Transcoded`. The other encoding is UTF-8. Each selected field starts on any byte, without reading past its end. Preserve every scalar, including NUL, U+FEFF and noncharacters. No signature handling, order inference, normalization, substitution or termination.

#### Scenario: Paired units at odd byte offsets
- **WHEN** decoding the eight bytes `41 00 36 83 3C D8 75 DF` at byte 1 of a larger LE buffer
- **THEN** output is `41 E8 8C B6 F0 9F 8D B5`, which converts to BE `00 41 83 36 D8 3C DF 75`

### Requirement: Strict conversion failure positions

MUST reject invalid windows first (`invalid_window`), then negative budgets (`invalid_limit`), malformed source (`invalid_utf8` or `invalid_utf16`), then excess output (`byte_limit`). Follow existing UTF-8 rules. Reject incomplete UTF-16 units and unpaired surrogates. For malformed data, at is the first invalid sequence's absolute zero-based byte start (the high surrogate for a bad pair); otherwise −1.

#### Scenario: Do not borrow a following code unit
- **WHEN** the LE window at byte 1 contains only `41 00 36 83 3C D8`, with the low surrogate still present after the window and a zero output budget
- **THEN** reject as invalid_utf16 at absolute byte 5, not as byte_limit, and return no data

### Requirement: All-or-nothing conversion budget

`Transcoded { ok: bool, code: string, at: int32, data: bytes }` MUST return independent bytes and empty code on success; otherwise ok=false with empty data. Check the entire field and exact output length without overflow before allocating the payload. Do not mutate or retain input, create intermediate strings or allocate per-scalar objects. Keep source stable. A second-pass inconsistency returns input_changed; concurrent edits are unsupported.

#### Scenario: Literal signature and zero
- **WHEN** encoding UTF-8 `EF BB BF 00 41` to UTF-16BE with five and then six output bytes allowed
- **THEN** the first call fails with byte_limit, the second returns `FE FF 00 00 00 41`, and decoding restores the exact original bytes

#### Scenario: Empty field
- **WHEN** converting zero bytes at the end of the input with budget zero
- **THEN** return ok=true, empty data, empty code and at=−1
