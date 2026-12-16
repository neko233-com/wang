## Why

Checked VM hot-load rollback preserves the old program and globals but cannot undo writes made to a configured logger file or host output. A provisional mutation can also silently change logging for the still-live generation on the same thread.

## What Changes

- Refuse effectful checked logger calls during preserving initialization using the existing hot I/O diagnostic.
- Preserve cold and committed logging, read-only `Log.Level`, and the VM's current no-op `Log.Flush`.
- Add exact isolated file, host stream, installed state, and post-commit checks.

## Non-goals

No change to logger API, direct native or hosted logging, or the existing staging of `Io` console output.
