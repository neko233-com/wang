## Why

Native ToString still had a separate fallback that rendered the backing handles of lists and classes as decimal integers. The existing native interpolation renderer supports checked sequences and already rejects unrenderable opaque types.

## What Changes

- Lower native ToString through the same typed renderer as interpolation.
- Render supported arrays and lists by values. Reject opaque, erased, and otherwise unsupported representations explicitly.
- Keep VM display, type checking, storage and native ABI unchanged.
