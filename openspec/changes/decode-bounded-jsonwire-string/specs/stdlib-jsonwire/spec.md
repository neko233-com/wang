## ADDED Requirements

### Requirement: Bounded exact JSON string decoding

The Wang decoder MUST accept exactly one quoted JSON string in a bounded byte window and reject any outside bytes in that window. It MUST validate UTF-8, controls, escapes and paired surrogates on an owned capture. It MUST enforce the exact decoded UTF-8 byte cap before allocation, returning no output bytes on failure. Existing scanning and duplicate-key policy MUST NOT change.

#### Scenario: Escaped scalars keep exact byte length

- **GIVEN** quoted raw Unicode and valid JSON escapes for controls and paired surrogates
- **WHEN** decoding fits the independent byte limits
- **THEN** the decoder returns exact UTF-8 bytes without normalization or source mutation

#### Scenario: An invalid or oversized window publishes nothing

- **GIVEN** framing outside the quoted literal, invalid UTF-8, an illegal escape or a decoded byte limit violation
- **WHEN** the one-string decoder reads the window
- **THEN** it returns a diagnostic byte offset when applicable and no partial output
