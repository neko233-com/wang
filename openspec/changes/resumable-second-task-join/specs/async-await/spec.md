## ADDED Requirements

### Requirement: Ordered second Task join in a bounded continuation

The existing experimental launch SHALL accept a second checked top-level Task join after a straight-line middle range. The first Bool and bounded valid spills SHALL survive across the second wait. The launch SHALL consume only one task capacity slot and one exit ticket across both waits.

#### Scenario: Second target is pending

- **WHEN** the first target becomes terminal but the second is still pending
- **THEN** the middle range SHALL execute once, the worker SHALL become available again, and the suffix SHALL not execute until second readiness is delivered

#### Scenario: Cancellation claims an initialized second-epoch frame

- **WHEN** direct cancellation prevents second-phase dispatch or wins before its ready result is delivered
- **THEN** the suffix SHALL not run, initialized owned slots SHALL release once, and terminal cancellation SHALL publish only after cleanup

#### Scenario: Unsupported spill or control flow

- **WHEN** a continuation needs another await, uses non-straight-line middle control or crosses the bound on owned or scalar locals
- **THEN** ordinary type checking SHALL reject it with no blocking fallback
