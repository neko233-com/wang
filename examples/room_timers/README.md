# Room timers

A deterministic Wang room simulation using the [timer](../../docs/timer.md) package. The [Windows x64 regression](../../docs/validation/foundation-69a39d0.md) checks source, `.wanglib` and native output against both snapshots below. No system clock, background worker, network or database is required.

```powershell
wang run examples/room_timers
```

The room reserves a player's slot for a fixed time after disconnect. A successful reconnect cancels the timer. At the exact deadline the reservation can no longer be resumed, even if a busy frame postpones physical removal. An expired slot becomes available after its cleanup event runs.

Alice reconnects at 90 ms. The first checkpoint at 100 ms contains both players. The next frame at 410 ms processes Bob's expiration first. A second call with the same timestamp consumes the overdue save, skipping two intervening periods. Expected stdout:

```jsonl
{"at_ms":100,"players":[{"grace_ms":-1,"id":"alice"},{"grace_ms":50,"id":"bob"}],"skipped":0}
{"at_ms":410,"players":[{"grace_ms":-1,"id":"alice"}],"skipped":2}
```

A negative grace value means connected. Checkpoints are in-memory JSON snapshots printed by the example, not durable storage. The timer budget counts emitted events, not the cost of serializing the players. The example models one owner per room, not a concurrent network server.
