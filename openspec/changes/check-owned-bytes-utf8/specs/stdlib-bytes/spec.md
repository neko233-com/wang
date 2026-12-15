## ADDED Requirements

### Requirement: Owned bytes report strict UTF-8 status without conversion

Under the Bytes capability, `Bytes.IsValidUtf8` MUST evaluate exactly one concrete owned `bytes` operand once and return `bool`. Reject `any`, views, and wrong arity at check time. Return false only for malformed or truncated UTF-8; empty input, NUL, and encoded U+FFFD are valid. Type or borrow errors are not false. Validation MUST NOT copy, allocate, mutate, or retain the bytes. `Bytes.AsString` keeps its strict, trapping behavior.

#### Scenario: Real replacement data is not a decoding error
- **GIVEN** one owned buffer encodes U+FFFD and another encodes it followed by a malformed sequence.
- **WHEN** the caller checks either buffer without converting it.
- **THEN** the first check returns true and the second returns false; both buffers retain their original bytes.

#### Scenario: A view cannot substitute for an owned buffer
- **GIVEN** a view or an erased value referencing the same bytes as a concrete owner.
- **WHEN** it is passed to the status check.
- **THEN** checking rejects that operand rather than emitting a false result.
