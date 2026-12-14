## Context

The second S3 child is linked, then offered a ticket. A full pool must not
turn this into a missing observation or into execution of its worker.

## Goals / Non-Goals

Exercise this one real 256-ticket boundary. Do not change capacity, write
scheduler state or model a failed child in the test. Do not claim a Wang
program, OS exhaustion, timer, general cancellation or performance result.

## Decisions

Pause PC1 after the first real delivery. Main holds one ordinary target
and registers 255 normal dormant Join frames. Let PC1 commit. Verify a
terminal second observer but no negative PC2 worker. Cancel all reservations
before allowing the independent target to complete. Distinguish retired
tickets from the 257 existing registry handles.

## Risks / Trade-offs

Blocking is confined to the isolated fixture. Never wait under the scheduler
gate. A timeout must terminate the test, not return from the target callback
and accidentally fan out the reservations.

## Migration Plan

Remove the isolated test and its record to roll back. No product migration.
