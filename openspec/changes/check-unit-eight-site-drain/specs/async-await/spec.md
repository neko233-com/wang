## ADDED Requirements

### Requirement: Full-capacity single-target Unit drain

The isolated compiler SHALL admit a single captured Task at eight sequential checked Unit sites only with the established seven-boolean, five-int32 spill profile and one discarded direct start at the root of main. The process SHALL drain this worker before exit. A terminal outcome MUST NOT occupy a spill.

#### Scenario: Already-completed target observed eight times

- **WHEN** all eight PCs observe the same completed Task
- **THEN** each PC SHALL consume one distinct delivery and run its own body once. PC8 SHALL import all twelve slots, including the last flag, and evaluate the final condition before printing the sum.

#### Scenario: Control or capacity mismatch

- **WHEN** a ninth wait, thirteenth spill, altered scalar profile, unsupported site count, extra capture, named or nested start, duplicate launch, or indirect main entry is supplied
- **THEN** the compiler SHALL reject the unsupported source before execution instead of selecting a synchronous fallback.

#### Scenario: Stale delivery

- **WHEN** the final PC receives an earlier ticket, an invalid control or an unproved incoming mask
- **THEN** it MUST NOT execute user code, overwrite a saved scalar or publish completion based on invalid state.
