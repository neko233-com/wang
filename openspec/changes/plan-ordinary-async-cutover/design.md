## Context

Five synchronous files have already migrated. The remaining two are coupled to the syntax smoke and nominal IR assertions. The 29 continuation fixtures have actual worker and lifetime obligations; replacing their syntax alone loses evidence.

## Goals / Non-Goals

Establish a single public rule for ordinary async calls and distinguish source inventory, execution parity and release authorization. Do not expose an alternate launcher, promote the isolated compiler, or claim production readiness.

## Decisions

[The source ledger](../../../docs/ordinary-async-cutover.md) owns the ordered groups, launch-site table, waiting semantics, rejection conditions and rollback. The source-only audit checks that table against the current baseline. A unit result is not a boolean, and refusal to create an ancestor cycle is not an observed terminal failure of the ancestor.

## Risks / Trade-offs

The snapshot scanner recognizes the current one-line call sites, not arbitrary Wang syntax. It intentionally reports drift during future migrations and must not become a permanent gate requiring the old API. The runtime proof needs existing controlled gates for dormant worker fixtures, not standalone execution of fixtures that wait on external signals.
