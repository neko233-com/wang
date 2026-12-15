## Why

A healthy source edit can remain queued while the VM runs a nested call. If the next source edit fails checking, the watcher can report the failure and then install the already obsolete queued program at the next safe point.

## What Changes

- Withdraw an unconsumed source offer when different bytes are proven at the same watched path.
- Use the existing exact inputs from a failed check if a transient unavailable poll did not prove the change.
- Keep active source state, already-taken offers, diagnostics, missing-input recovery, and archive/host loading unchanged.

## Impact

- Affected spec: `hot-reload-modules`.
- Affected source: source watcher byte observations and CLI source watch publication.
