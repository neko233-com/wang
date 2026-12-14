## ADDED Requirements

### Requirement: A checked bounded Unit range reuses a site but not a delivery

The isolated compiler SHALL certify one fixed-target repeat with checked 0..N bounds from one through eight iterations. Its range binding, projections, immediate convergence, effect helpers and optional guarded Break MUST agree with the ordered checked program.

#### Scenario: A terminal target is observed again

- **WHEN** a successful iteration has not exhausted its budget and has not taken an authenticated Break
- **THEN** the same PC SHALL receive a new delivery at the next cursor, preserving its initialized mask without persisting the previous nominal result.
- **AND** an inconsistent cursor, budget or target SHALL fail closed before the next iteration's effects.

#### Scenario: A guarded iteration exits or faults

- **WHEN** the guard takes the Break for this checked LoopId
- **THEN** the worker SHALL release the lexical clone, skip the suffix, retire the counter and observe the convergence target with the original root payload.
- **AND** a guard fault or terminal cancellation SHALL not grant the convergence edge.

#### Scenario: A matching selector has no checked early-exit authority

- **WHEN** the captured tasks and repetition count match but the LoopId, effect closure, counter width, lexical binding, immutable entry or guarded exit differs
- **THEN** admission SHALL reject the substituted plan even if both packed words match.
