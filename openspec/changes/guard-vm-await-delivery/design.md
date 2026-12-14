## Context

A fresh worker VM executes one checked step. The ready queue carries an
outcome, not a request to inspect a Task again. In the former optional slot
both "ordinary code" and "already consumed" looked like None; a different
expression ID also fell through to the blocking path. These conditions are
internal invariant failures, not known accepted Wang source patterns.

## Decisions

Distinguish ordinary evaluation, an armed checked expression and a closed
delivery window. Only a matching boolean Join may claim the frozen outcome;
the closed state remains active through the rest of the step, including
helpers. A deadline start has no claim. Reject a bad first binding before
the tail executes. Keep cancellation checks and the existing Bind evaluator.
Release authenticated TaskSlot references together with captured and spilled
values before calling the single task terminal gate.

## Risks / Trade-offs

A valid loop revisits the same expression in a new step. Enforce one claim
per step, not a process-wide set of seen IDs. Leave the ordinary synchronous
consumer untouched. Failure flows through the same cleanup and scope drain
as other VM errors. No extra allocation, global lookup or wait is needed.

Future checked payloads need a distinct projection instead of Join's bool.
Move it from the same armed state, validate the destination type before
consumption and stage the producer's value at the existing TaskState gate
until child drain. Only the final aggregate success may release Ready(value);
cancellation and failure discard the staged value. That producer change and
the language-level typed consumer are outside this change.
