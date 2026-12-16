## ADDED Requirements

### Requirement: ZLIB bounded single-stream decoding

The Wang decoder MUST validate the input window and enforce independent input, output and work limits. It MUST admit stored, fixed and dynamic DEFLATE blocks within one dictionary-free zlib stream and validate header, symbol tables, block termination and Adler32. Failures MUST expose no partial bytes.

#### Scenario: A match cannot exceed its producer history

- **GIVEN** a match with a distance exceeding emitted output or the declared window
- **WHEN** a bounded stream is decoded
- **THEN** it is refused instead of reading outside the validated history

#### Scenario: Copies preserve intentional overlap

- **GIVEN** a valid back-reference whose length is greater than its backward distance
- **WHEN** the decoder copies it
- **THEN** the bytes include already-produced bytes of that match, and checksum validation covers all decoded output

#### Scenario: Malformed framing does not produce bytes

- **GIVEN** an invalid tree, checksum mismatch, trailing stream bytes, reserved code, or exhausted bound
- **WHEN** decoding is requested
- **THEN** the caller receives an error and no partial output
