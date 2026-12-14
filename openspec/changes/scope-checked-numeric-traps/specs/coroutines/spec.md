## ADDED Requirements

### Requirement: R15-fallible-numeric-traps — Checked numeric traps in a scoped worker

A checked `Task.LaunchFallible` worker MUST handle integer div/rem by zero and ordered NaN comparisons through its scoped failure path. The typed trap MUST be recorded once after both operands run once in order. The worker MUST skip subsequent evaluation, run supported cleanup and finish as failed, not cancelled. Other invocations MUST retain ordinary failures.

#### Scenario: Nested checked helper fails during argument evaluation
- **WHEN** a checked integer helper traps during the first argument of another call in a fallible worker
- **THEN** the helper and worker return through supported cleanup without evaluating the next argument, and the joiner and ancestor can observe terminal failure without exiting the process.

#### Scenario: Checked helper called synchronously outside an opt-in worker
- **WHEN** main or a legacy worker directly calls the same reachable helper and the numeric guard traps
- **THEN** it is not recovered as a scoped failure and follows the unchanged ordinary backend failure path.
