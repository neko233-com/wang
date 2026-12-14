# Verified on Windows

On NEKO233, run `pwsh -NoProfile -File scripts/verify-windows-private-task-lifecycle.ps1 -ScopeEdges` with the local MSVC toolchain. The fixture uses separate channel gates for a successful leaf and its still-running parent; the child alias remains observable. It separately checks inherited cancellation, failure aggregation and rejected late Cancel calls. Ordinary source VM and fresh default self-linked PE exited 0 with identical stdout and only the expected checked worker failure on stderr.

| Snapshot | 010f0ff runtime, private PE | New runtime, same-object private PE and private VM |
| --- | --- | --- |
| Held leaf | 2 live / 0 terminal parent links | 2 / 0 |
| Leaf joined, parent still held | 1 / 1 | 1 / 0 |
| Actual root drain complete | 0 / 4 | 0 / 0 |

The native before/after adapter used the exact same Wang-generated object (`e3bb0e2711f07ad741f1c1f5eebe1ca9a956acac104bc1cc83e6c6d66fc673e4` in the measured run). The normal rebuilt runtime COFF is `94134eceb0a1e14886922d60153b015cc0210b167c7ab7042a2090f1df60a6f5`. The observer never adds a drain or changes ordinary stdout.

The result counts completed parent notification links, not aliases, retained bytes or user-visible Task records. The registries still keep the seven terminal records in this scope fixture. VM cancellation-flag ancestry and ordinary invocation storage are unchanged. No public Task API, hosted or other-target parity, Task reclamation, memory saving, or speed improvement is claimed.