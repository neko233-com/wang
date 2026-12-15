## Context

The VM, active frames and submitted workers can legitimately need their
own checked graph. The initial build or package should not hold an
additional strong reference just to keep an observation loop running.

## Decisions

1. In `wang-cli/src/run_start.rs`, consume the source build. If watching,
   snapshot the exact checked inputs before moving the program, retain
   paths, file count and session, and set the same VM module policy.
   A failed cold load returns no watcher. No new thread is introduced.
2. Move the decoded initial program in `wang-cli/src/main.rs` and
   `wang-host/src/lib.rs` after existing checks and metadata use.
   Archive observation already retains a fingerprint rather than code.
3. Use weak project witnesses in a finite private source fixture. Keep
   launch metadata and the reload slot alive beyond VM drop. A valid
   hosted library cannot replace an application; the next valid application
   inherits the live counter. Do not claim an old project is reclaimable
   while actual callers, jobs or other owners retain it.

## Scope and rollback

The in-process test observes source ownership, not a running CLI watcher
or DLL unload. Archive transfers are separate source-level changes pending
their own build or runtime evidence. No assertion about parse cache
lifetimes, process memory, release timers or native code retirement.
Reverting this change restores the previous launch-only references.
