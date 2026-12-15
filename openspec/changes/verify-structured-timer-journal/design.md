## Context

[Room timers](../../../examples/room_timers/src/room.wang) consume batches in order. The [timer tests](../../../crates/wang-core/stdlib/tests/timer.test.wang) exercise coalescing and ties. The [existing structured test](../../../tests/structured-log.test.wang) checks a single file. Neither provides a journal across both sinks and two rollovers.

## Goals / Non-Goals

Observe the public path from the single-owner Wang queue to structured records, independent per-stream routing and exact dated files. Do not introduce a logging facade, change scheduling, infer stream interleaving, measure allocation, claim no rendering work inside the filter or cover concurrent writers, non-ASCII paths, I/O failures and retention beyond two rotations.

## Decisions

- Use `timer.schedule` and its existing heap, not an imitation queue. At 36 ms the periodic schedule has elapsed phases 5, 15, 25, 35; the next phase is 45. A tie with the earlier registered periodic key is resolved in its favor. A one-slot budget demonstrates a backlog without sleeping.
- Give each log call a fresh decimal trace: level contributes 1, message 2, fields 3. Assert 23 for the two-argument entry and 123 for the dynamic entry, including suppressed DEBUG. The event data is read from the actual batch. A second visible output or a missing argument cannot be masked by a final count.
- Use an inverted insertion order for ordinary JSON fields and an unsorted nested object. Compare the exact UTF-8 bytes without reserializing captures. The expected records are fixed separately in [validation.md](validation.md), not taken from a backend run.

## Risks / Trade-offs

Rolling filenames are relative to the working directory. Use an empty process-owned ASCII directory for each route, never the checkout or a pre-existing log directory. Keep the archive install notice separate from application stderr. A success on this case is not a guarantee about all journal users, clocks or platforms.
