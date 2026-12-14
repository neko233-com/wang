## Why

Owned-mode checking already rejects certain borrow escapes, but direct
field/index writes and built-in mutable methods could still modify the
caller's ordinary borrowed storage.

## What Changes

Diagnose writes through known read-only storage in reachable source from
the user's package when explicitly checking ownership. Keep ordinary builds
and independently owned mutation unchanged. This does not add mutable loans
or general effect/escape analysis.
