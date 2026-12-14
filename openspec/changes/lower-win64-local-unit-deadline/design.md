## Context

The ordinary local timer route already allocates a linked deadline on the continuation's worker. Its external observer counterpart has no start phase. Neither legacy Boolean delivery nor treating the local as a capture is correct.

## Goals / Non-Goals

Preserve one prologue and checked duration evaluation, truthful failures, independent cancellation and retained-owner cleanup. Do not admit arbitrary local producers, aliases, fallback Join, a second wait or a scoped parent.

## Decisions

- Keep IR bit 38. Native code combines it only with existing Unit bit 40 for the one proved root-only layout: signed delay, channel and retained owner. It contains no selector, edge or spill. Do not change legacy bit 38.
- PC0 accepts start control zero, returns the existing nonzero duration encoding and has no nominal delivery. PC1 receives only a real terminal control (3, 4 or 5); control 2 means release only at either PC. Preserve the existing scheduler's heap gate, child linkage, signed payload, cancellation pulse, pending tickets and final drain.
- Prove the three direct starts and paired, ordered, exclusive channel reads. The certified channel has capacity one. Validate its identity and exact occupancy before the already-joined root takes the result. Missing data is an error, never a replacement sentinel or ordinary blocking wait.

## Risks / Trade-offs

The narrow shape is intentional. A physical timer-capacity failure is different from activation admission failure. Only an activation reaching its continuation may publish the source's failure effect. Private C stand-ins cannot prove generated code, Arc behavior or Wang output. Roll back to the isolated E1 parent before integration if necessary.
