## ADDED Requirements

### Requirement: Ordered boolean match reads during global initialization

During global initialization, checked boolean matches MUST exclude reads in guards and results proved impossible by the subject and earlier winning arms. The analysis MUST retain every possibly evaluated subject, guard and result, including inside statically resolved synchronous calls. This rule SHALL NOT relax match typing or static coverage checks.

#### Scenario: Mismatched pattern or earlier winner
- **WHEN** a later required global occurs only in a nonmatching boolean arm or after all remaining boolean values are consumed
- **THEN** those occurrences do not cause E_GLOBAL_INIT_ORDER, even if a skipped guard would read that global.

#### Scenario: Unknown guard and partial coverage
- **WHEN** a subject, reachable guard, possible result or fallback after an unknown guard can read a later required global
- **THEN** E_GLOBAL_INIT_ORDER identifies the direct read or root initializer call and preserves the reachable helper and declaration locations.

#### Scenario: Invalid dead arm
- **WHEN** a boolean match contains an ill-typed or statically redundant arm, or omits required coverage, despite a known subject
- **THEN** ordinary match checking still rejects it.
