## Why

The game atlas guide saves the final PNG with a direct truncating write. If export fails partway through, it can leave the previously published preview incomplete. Wang already has atomic replacement for text, but not for an owned byte payload. Text and hex round trips are the wrong surface for binary assets.

## What changes

- Add typed Sys.FsWriteByteBufAtomic and the Wang-owned fs.write_byte_buf_atomic wrapper.
- Reuse the interpreter's text staging path on a borrowed byte slice and Win64's existing explicit-length atomic operation on the normal owned Bytes carrier.
- Verify one atlas replacement, one empty replacement and one denied write in private file roots.

## Impact

No new C, COFF, ABI slot, path traversal, OS policy, network, external processes or existing API behavior. The default Windows x64 scope does not imply concurrent path-race, crash recovery, power-loss durability or complete E04 coverage.
