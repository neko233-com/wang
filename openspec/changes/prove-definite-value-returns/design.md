## Context

The old checker only recognizes explicit returns, nested blocks and if/else
pairs where both arms return. The generic declaration certificate uses this
same predicate. A naïve extension to `while (true)` would incorrectly accept
a return following a conditional break in the same iteration.

## Decisions

- `checker.rs` invokes a separate fallback only after checking the whole
  body, only where the old proof failed and the existing `plain_free` gate
  holds. Methods, annotations, generics and async functions keep the old rule.
  Script entry generation and cached body replay are unchanged.
- `checker/initialization.rs` only shares the existing Boolean recognizer
  within this checker. A decisive left operand can skip a right operand. An
  unknown left operand never becomes a constant by inspecting the right.
- `checker/definite_return.rs` visits each reached statement at most once.
  A return discharges its path. An unknown if joins the remaining exits from
  both arms; only fallthrough may enter the next statement. A break survives
  later returns until its nearest loop converts it into outer fallthrough.
  A known-false loop contributes only fallthrough. A known-true loop cannot
  rely on its backedge. Continue, unknown loops and ranges stop this additional
  proof instead of being taken as evidence of termination.

## Risks and rollback

Unnecessary fallback returns may still be required for predicates, ranges
and mutable state beyond this deliberately small proof. No new checker fact
is used to erase a branch or bypass ownership checks. Reverting this change
restores the conservative diagnostics; code written to the new rule will
need an explicit fallback on older compilers.
