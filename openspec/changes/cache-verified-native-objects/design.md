## Scope

One Windows user-scoped cache slot, opt-in on the existing native backend.
The checked filesystem wrapper owns the build and exposes only immutable
checked data and explicit pruning. The exact prepared native ISA and CLI image
complete the key. The AOT branch runs before object emission; it always
creates the current retention plan and passes the selected object through the
current linker. A hit recovers both object bytes and reflection evidence.

## Trust Boundary

Use Windows Known Folders and require a fixed local volume and ordinary
non-reparse directories, pinned while in use. Bind the receipt to Windows
user credentials via DPAPI; verify length, schema, input key, digest and COFF
kind/architecture before linking. An arbitrary program executing as the
same OS user is outside the trust boundary. No repository-supplied files or
paths are accepted as cache storage. Only publish a linked object when no
generated C thunk is needed. Temporary files are bounded, private to this
cache, and only become readable cache entries through atomic rename.

## Deferred

Per-module reuse needs a stable boundary between objects rather than
whole-program module/type IDs and metadata. Incremental frontend semantics,
cross-platform persistence, hosted/toolchain caches, and a disk budget beyond
the bounded single slot are not included.
