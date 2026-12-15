## Context

The read primitive already validates ranges, supports source and import
identity, and lends the original backing bytes. Reuse its storage and range
guards instead of creating a new mutable view object or copying on return.

## Goals / Non-Goals

Grant a single writer narrowly checked byte operations without exposing a
general loan, a callable writer handle, suspension, or transfer. Raw
`View`/`Sub` aliases and `Slice` copies retain their original semantics.

## Decisions

- Resolve a direct writer by module and function. The explicit var memview
  signature is only admissible when selected by a checked write site.
  Ordinary direct calls and function references cannot use that grant.
- Inspect the owner's lexical binding, evaluate both bounds in order, and
  require the same fresh, unexposed byte buffer after both evaluations.
  Joins require freshness on all paths. A fresh assignment creates a new
  owner, not a claim about previously exposed storage.
- Inspect all checked writer instructions, including unreachable arms.
  Admit the reader's scalar sublanguage plus simple indexed stores and
  standalone Set on the exact receiver. No raw alias, global access,
  delegation, re-entry, await, spawn or retained value.
- Pass only owner, start and end as ordered runtime operands. The checked
  target is retained by identity. Use the same VM backing storage and
  native op 12 stack descriptor. Pre-entry range failures retain the
  existing read-window diagnostic. Interior failures are not a rollback.
  The native callback remains local like other var-parameter functions.

## Risks / Trade-offs

Conservative rejection of already exposed owners is deliberate. No general
alias analysis, no raw lifetime enforcement or guarantee of zero VM
descriptor allocations follows from this proof.
