## Context

An ordinary signed counted guard consumes one sum slot and three Task captures. This second profile uses the same spill schema with four Tasks instead: the fourth is the exit operand, not a retained owner. The branch is decided before each registration, never by reevaluating the source expression or reading both results.

## Decisions

Use the checker-reverified match and the exact four-trip alternate metadata (secondary slot 2, live mask 0xA). Zero is the canonical packed parity schedule; another live pattern, an explicit alias, or zero IR iterations is not permission. Require all four captures to be registered; the two competing captures must differ. The typed route uses the existing signed profile without a guard and the existing repeat edge tuple. It cannot run as a child.

PC2 commits only slot 2, signed int32. Check the induction cursor against remaining budget before deriving the selected capture and on each claim. Reuse the existing provisional write, under-lock rearm, rollback and single release path. Cancellation of one target projects Cancelled only for that target. Cancellation of the waiter does not affect any target.

## Risks and validation

A selector reconstructed from a stale budget could attach to the wrong list. An early exit could skip a required await. Exercise the real waiter lists, frozen outcomes, malformed admission, cancellation and rollback with a private callback probe. The compiler and integrated Wang executions have separate gates. Rollback: remove this closed route only, retaining the prior guarded and read-only ranges.
