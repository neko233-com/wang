## ADDED Requirements

### Requirement: Exclusive scoped byte writes

`Bytes.WithWriteWindow(owner, start, end, writer)` MUST lend a checked half-open range of an unexposed fresh byte buffer to one direct synchronous `fn(var w: memview) -> int32`. Only local scalar operations and reads or writes of that window are permitted. The implementation MUST reject loss of exclusivity or any escape, and validate the complete range before entering the writer.

#### Scenario: Write through to the original buffer
- **WHEN** the owner and writer are proven and the bounds are valid
- **THEN** the bounds run once in order and writes affect the corresponding owner bytes without copying the payload. Only an int32 result leaves the call.

#### Scenario: Reject exposure and re-entry
- **WHEN** a reachable path exposes the current buffer, or any writer arm can retain, delegate, suspend, re-enter or access a global
- **THEN** checking rejects the operation even without optional ownership analysis.

#### Scenario: No callable authority outside the loan
- **WHEN** source attempts to invoke a writer directly or use it as a function value
- **THEN** checking rejects the use; a read-only reader has no write permission.

#### Scenario: Empty tail versus invalid range
- **WHEN** the range is empty at the end of the buffer
- **THEN** the writer receives an empty window. A reversed, negative, overlong or out-of-buffer range fails before the writer runs.
