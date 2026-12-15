# Cooperative retirement of an explicitly owned Rust archive

`run_owned_archive_until` accepts a monotonic `OwnedArchiveStop` token
for one invocation. A caller can request retirement without borrowing the
VM, installing a callback, or starting a timer thread. The running root
acknowledges the request only at its normal restartable statement boundary
when no nested frame is active, before taking another watcher offer.
`StoppedByOwner` is separate from an ordinary exit code or a runtime error.

The root returns no further application statements once it acknowledges
the stop. The watcher observes the same latch and the owner joins it; accepted
finite workers run normally, drain and join. This supplies no wall-clock
deadline, child cancellation, interruption of blocked or foreign code,
or permission to unload the native host. The original Rust archive entry,
legacy C entry, and CLI are not given the stop signal.

`owned_tests::caller_stop_retires_owned_root_at_boundary_without_cancelling_worker`
packs one trusted local synthetic source in-process, using the real Rust
archive owner and actual watcher. It observes the old nested root and its
accepted worker before requesting stop twice and releasing the nested
helper. The nested helper records its result; the next top-level statement
must not execute. A separately permitted finite worker still records
its normal result before typed stop and real watcher/worker joins return.
Every fixture/control wait is bounded, and the fixed markers live only in
a new isolated local directory, without changing process cwd or environment.
