## ADDED Requirements

### Requirement: Incremental canonical byte encoding

Each Base32/Base64 codec MUST provide an ordered incremental encoder with independent cumulative raw-byte and ASCII-wire budgets.
Each push MUST validate and admit the window and projected canonical output including final padding before reading input or allocating output.
It MUST emit only new complete quanta and retain only a bounded scalar carry, not caller buffers.

#### Scenario: Stream one scan record in disjoint windows
- **GIVEN** octets FB and FF between unrelated version and status bytes
- **WHEN** the consumer submits the two selected one-byte windows to the unpadded Base64URL writer
- **THEN** the completed link is `-_8` and the existing Base32 label remains `7P7Q====`

#### Scenario: Budget failure for data whose output would only occur at finish
- **GIVEN** three accepted raw bytes in a padded Base64 stream with a seven-byte wire budget
- **WHEN** a fourth raw byte is submitted
- **THEN** projected eight-byte canonical output causes immediate sticky refusal, with earlier input/output counts unchanged

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** Finish MUST emit the short group once; concatenated output MUST match the one-shot codec exactly for every split, alphabet and padding choice.
- **AND** A bad window MUST be retryable without state change.
- **AND** Invalid limits and exceeded budgets MUST remain sticky and MUST NOT commit any of that call's input, output or state.
- **AND** Prior emitted quanta remain the caller's responsibility.
- **AND** After successful finish further input MUST be refused and repeated finish MUST return empty; counts MUST distinguish accepted raw bytes and emitted ASCII.
