## ADDED Requirements

### Requirement: Bounded incremental Base32 and Base64 decoding

An explicit codec SHALL decode one ordered value from caller byte windows with cumulative wire and decoded-byte limits. A successful feed SHALL return only newly completed full groups. A failed feed SHALL publish no bytes and advance neither committed count. Bad windows SHALL be retryable; bad wire or exceeded limits SHALL latch the first absolute failure. Earlier successful output SHALL remain valid.

#### Scenario: Windows and budgets span feeds

- **WHEN** a value spans byte windows, including an invalid caller window followed by a corrected one
- **THEN** complete decoded groups SHALL be returned in order without retaining a caller window

#### Scenario: A feed fails after a complete group

- **WHEN** a feed contains a complete group followed by an invalid byte or exceeds a cumulative limit
- **THEN** it SHALL return no output, retain both prior counts, and retain its error for later operations

### Requirement: Strict incremental tail publication

A codec SHALL honor the selected alphabet and padding mode, validate tail length and unused bits, and withhold any short final group until successful finish. Finish SHALL return the tail only once, and subsequent feeds SHALL be refused. The existing one-shot API SHALL remain unchanged.

#### Scenario: Padded or unpadded final groups

- **WHEN** a final group spans multiple feeds
- **THEN** only valid selected padding and zero unused low bits SHALL allow the final bytes to be returned once

#### Scenario: Malformed trailing bytes

- **WHEN** input data follows padding or the padded spelling is incomplete, excessive, or noncanonical
- **THEN** the decoder SHALL reject the malformed value without publishing the pending tail
