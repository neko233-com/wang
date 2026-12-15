## Why

Transient game columns often contain signed row IDs and unsigned masks as well as binary32 values. Ordinary List does not promise compact storage. Reuse the existing checked ownership and four-byte geometry rather than erasing those element types or inventing a second storage backend.

## What Changes

- Admit exact local `PackedList<int32>` and `PackedList<uint32>` with explicit constructors and matching lexical read/write windows.
- Keep one combined two-owner limit and the existing non-escaping, synchronous operations. Distinguish signed and unsigned reads even when words have the same bits. No dynamic views, new ABI or allocator.
