## ADDED Requirements

### Requirement: Provisional checked VM loads cannot publish logging effects

During preserving initialization the checked VM SHALL refuse a logger configuration change or record emission before dispatch, using `E_HOT_RELOAD_UNCOMMITTED_IO` at the call. Current read-only level queries and the no-op VM flush SHALL remain available. Cold initialization and calls after commit SHALL retain existing logger behavior.

#### Scenario: A rejected replacement attempts to log or change logging
- **WHEN** a checked preserving initializer tries to emit a log record or change the logger
- **THEN** the old configuration, installed generation and its state stay intact
- **AND** no candidate record is delivered to the file sink or either host stream

#### Scenario: The replacement only queries logging before commit
- **WHEN** a preserving candidate reads the active level or calls the current no-op flush in its initializer
- **THEN** these calls do not block commit
- **AND** its committed code can still emit ordinary log records
