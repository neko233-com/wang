## Context

The [two-child contract](../../../docs/ordinary-async-two-child-proposal.md)
always reaches the same second start on successful completion of PC1.
Here the control split is *inside* the checked argument. It does not
select a producer, add a suspension, or grant permission to skip PC2.

## Goals / Non-Goals

Support both lexical orders of true and false. Preserve the original
operand, four captures/ten scalar words bound, two delivery words and
AfterExhaustiveMatch. Do not infer permission for match calls in the first
argument, nested match expressions, effects, helpers, guards or aliases.

## Decisions

- Lower and verify the body twice, from source and from the statement cache.
  Authenticate the expression, ordered literal patterns, discriminator and
  result expressions, including the hidden arm's exact use-to-definition
  bindings. A constant wildcard or guard is not coverage. The existing
  cleanup walker scans the entire argument as caller code.
- Mark reads in the predecessor segment. A definition used by just one arm
  is still required across the first cut. Do not transfer it across the
  second unless it has a later lexical use. No runtime tag or extra slot is
  needed for this value-producing decision.
- Keep the original expression as the sole input to the VM's PC1 evaluation
  and the Win64 staged argument lowering. No arm is extracted into a new
  statement. A trap after the first marker precedes admission of child two.
  The predecessor owns cleanup, with no second observation and no replay.

## Risks / Trade-offs

Same masks and the same callee are not proof of equal arm order or equal
definitions. Cold archives rebuild the proof from checked source. A future
change allowing different launch targets, optional suspension or a mutable
branch join needs separate control-flow and ownership evidence.

## Migration Plan

Keep the private gate closed by default. Reverting this change restores
the previous argument restriction. No packaged layout or generation state
crosses a compiler boundary.
