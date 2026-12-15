## ADDED Requirements

### Requirement: Independent canonical byte-window evidence

The Windows Base-N corpus SHALL compare all four alphabets, each padded and raw, with expected wire bytes independent of the Wang encoder and decoder. Decoding MUST receive the reference spelling, not the encoder result. An empty success MUST remain distinguishable from a failed decode returning zero bytes.

#### Scenario: Ordinary and binary payloads

- **WHEN** the corpus processes the empty payload, ASCII and UTF-8 keys, the 15 nonempty prefixes of the fixed binary sample and all 256 octets in order
- **THEN** each of the eight modes produces its exact reference text and decoded byte sequence with a limit equal to the payload size
- **AND** the observed inputs retain their contents across the operations, including a write to a nonempty decoded result

#### Scenario: Byte limits and window bounds

- **WHEN** the 256-octet case is decoded with a limit of 255 or -1, or a selected window extends one byte beyond the buffer
- **THEN** the results carry `limit_exceeded`, `invalid_limit` or `invalid_window`, respectively, with no partial output and a decoded error offset of -1

#### Scenario: Spelling error after a complete group

- **WHEN** a valid full quantum precedes a wrong alphabet digit, impossible digit count, incorrect padding policy or nonzero unused final bit, within a window starting at byte 2
- **THEN** each mode reports the documented error with a zero-based absolute byte offset and no prefix bytes

#### Scenario: Windows evidence

- **WHEN** this comparison is recorded as passed
- **THEN** the same candidate's source VM, isolated source-absent archive and actual Windows x64 native executable each match the reference transcript and the unchanged inventory consumer's output, with successful exits and no native fallback
