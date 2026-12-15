## ADDED Requirements

### Requirement: EH6 cold initialization failures have runtime status

After source or archive checks, an error evaluating a global initializer MUST return `WANG_ERR_RUNTIME` (4) and notify the configured diagnostic callback with that code. The engine MUST keep the previous program, globals and owned result handles. The decision MUST use the failing stage, not diagnostic text.

#### Scenario: A configured extern declines initialization

- **WHEN** a checked global initializer calls a registered host function that returns nonzero during `wang_embed_eval` or `wang_embed_load_bytecode`
- **THEN** both entry points report runtime failure, with the candidate's source location and cause
- **AND** the source result slot is untouched and the previous engine state is usable; the callback itself is not undone

#### Scenario: Admission and application outcomes are distinct

- **WHEN** parsing, checking, archive validation or VM cold preflight rejects a candidate
- **THEN** the existing compile status (3) applies, without evaluating any candidate initializer

#### Scenario: A recoverable application error stays in Wang

- **WHEN** a Wang function handles a normal `Result.Err` internally and returns a supported scalar
- **THEN** the call succeeds without a runtime diagnostic
