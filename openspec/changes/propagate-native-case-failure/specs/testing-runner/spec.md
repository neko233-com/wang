## ADDED Requirements

### Requirement: Stop a synchronous native test at the first checked failure

The native test runner MUST preserve the first checked failure, stop the failing synchronous call chain before later observable effects, and report exactly one result for each selected case without spawning a process for each case.

#### Scenario: A nested checked failure precedes more work

- **WHEN** a synchronous helper fails while evaluating a case argument or callback
- **THEN** later arguments, callbacks, stores and statements on that path do not execute
- **AND** cleanup runs for initialized owners, and the case reports its original cause once

#### Scenario: Another case follows the failure

- **WHEN** a later case in the same native file is selected
- **THEN** the runner starts it with fresh per-case state in the same image
- **AND** the file still reports a failure if any selected case failed

### Requirement: Include global initialization in the native case boundary

The native runner MUST establish the failure scope before per-case global initialization.

#### Scenario: Setup fails before a test body

- **WHEN** a global initializer reports a checked failure
- **THEN** remaining initializers and the test body are skipped for that case
- **AND** the next selected case attempts its own initialization

### Requirement: Keep propagation specific to test execution

A standalone non-test program MUST NOT import the case setup and polling helpers from generated code.

#### Scenario: A non-test entry point performs a checked operation

- **WHEN** the compiler emits a standalone program rather than a test image
- **THEN** its generated code does not use the test case failure protocol
