## Design

Make the running context explicit: idle, restartable root entry, cold initialization and provisional hot initialization. A watcher candidate is consumed only inside the restartable root frame, so nested or named calls cannot receive the restart sentinel. Preserve the existing transactional load and restore the caller's phase after both success and rollback.

Deny dispatch during provisional initialization, before allocating task handles or scheduler tickets, using a stable diagnostic. Already admitted work runs the previously captured checked project. Tests use an actual publishing thread with a host handoff and real VM workers.

Owned area: interpreter publication phase and job entry points, behavioral regression and hot reload contract. No native or C lock edits.
