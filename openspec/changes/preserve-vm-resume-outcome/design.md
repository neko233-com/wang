## Context

The task record already chooses one frozen terminal value after body cleanup
and scope drain. Readers of an already-complete task and dormant waiters share
that value. The queue must not invent a target failure when refusing a cycle.

## Goals / Non-Goals

Retain the exact status until the consuming expression. Do not add a public
Task type, a completion allocation, a registry lookup, a blocking fallback, a
second launch path, or a new target-specific API.

## Decisions

Use an internal `ResumeJoin::Terminal(TaskOutcome)` or `ResumeJoin::Cycle`.
Registration that notices an already-cancelled waiter still discards its own
frame instead of delivering anything. A later cancellation remains subject
to both the scheduler and VM cancellation checks. The existing boolean Join
consumer returns true only for Completed. Unlike a second lookup, this also
preserves which event was claimed when cancellation races a ready queue item.

## Risks / Trade-offs

A representation-only test would miss errors at the consumer. Hold the only
worker, inspect the actual one-shot queue item, requeue it unchanged and have
a checked Wang worker assert the public boolean projection. Exercise both
registration orders and use a child to delay the terminal publication.
Future typed payloads must be staged before and published by the same gate;
this change transports status only and makes no claim about typed ordinary
async, cancellation of I/O, native delivery representation, or reclamation.
