## Why

A streaming UTF-8 decoder needs an owned string, but its validated contiguous
bytes do not need to pass through an additional owning byte slice. A published
raw view would widen the lifetime and mutation surface.

## What changes

Add a checked, synchronous Bytes window-to-string snapshot. The existing
streaming decoder uses it only for already validated contiguous bytes. Keep
the existing Bytes capability, decoder state, and all existing view APIs.
