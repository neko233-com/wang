## Why

The documented byte echo still creates a permissive zero-copy MemView just to hand a checked byte range to a synchronous transport. It does not need to make a view value available to Wang or allocate a packet copy.

## What changes

Add one checked TCP send-window entry and use it in that documented echo. Preserve the existing whole-buffer and raw-view APIs, benchmark sources, and receive gateway. The compile-time owner proof is deliberately stricter than generic byte capacity or a type label.
