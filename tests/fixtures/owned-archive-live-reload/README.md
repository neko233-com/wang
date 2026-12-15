# Windows x64 R12b: one live ABI 2 archive replacement

Targeted Windows witness for the public Rust owner `wang_host::run_owned_archive`.
It does not add a runtime mode or a native export. The actual W85 run passed; see the [W85 evidence](../../../docs/windows-w85-validation.md).

## Inputs and owned scope

- Pack the two fixture directories as checked ABI 2 `server`
  archives with the same approved Wang CLI, once per version. Retain the
  source and artifact hashes separately. Give the owner only the archive:
  no fixture source or local source resolver in the test working directory.
- Start the `owned_archive_live_reload` example without arguments in a
  newly created private `r12b-live-<nonce>` directory, initially containing
  only the exact v1 bytes as a regular `live.wanglib`. Stage the already
  hashed v2 elsewhere inside the same owned parent, on the same volume.
  The owner does not write or delete files. The supervising verifier owns
  the replacement and creates only `release-root` and `release-old-worker`
  in that run directory, as new regular files.
- A bounded before-execution Job captures the owner's actual stdout,
  stderr, exit and descendants. Leave two ordinary worker slots available
  without tuning the machine; with only one slot the witness must hold.
  Apply a bounded outer deadline independent
  of Wang's two 12-second cooperative deadlines. Worker polling sleeps
  only pace file checks, never decide event order.

## Positive sequence and evidence

1. Before replacing any archive, require both flushed
   `R12B_V1_NESTED_READY` and `R12B_V1_WORKER_READY`. Either may occur first.
   Both gate files must still be absent.
2. Replace the exact watched leaf once with the complete verified v2
   archive. Observe the actual watcher queue v2 while both gates remain
   closed; this is **not** a commit receipt. Keep the old-worker gate closed.
3. Open `release-root` only. Require `R12B_V1_NESTED_107` before actual
   `R12B_V2_ENTRY_211_POINTS_11`. The nested tail still reads v1; the
   restarted entry reads v2 and retains v1's hot increment, not v2's 100.
4. Require `R12B_V2_WORKER_229` with no v1 worker tail so far. Only now open
   `release-old-worker`. Its subsequent `R12B_V1_WORKER_117` is from a
   helper reached after the v2 commit and new-worker admission. No wait
   on the old worker occurs before the commit; shared hot channels or
   timeout-derived observations are not part of the witness.
5. Require the owner's separately reported joined watcher and zero
   panicked, nonempty joined worker pool, Wang exit 36, and natural host
   exit 0, both streams at EOF and no owned processes left. Worker-pool
   joins count OS threads, not fixture task bodies. The exact ordered tail
   markers are separate evidence for which generation each task used.
   Any timeout marker or fallback v1 exit fails the witness.

This covers favorable ordinary ABI 2 watcher publication with an in-flight
old nested call and old worker. It does not prove old-graph Weak retirement
at this public boundary, archive rejection or recovery, filesystem
durability, broader external effects, foreign-thread cleanup or native DLL
unload. The independent verified-request Rust lease and configuration
tests cover different routes, not this watcher.
