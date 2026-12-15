## Context

In `wang-core/src/builtins.rs`, sequence membership, map search and set operations use `values_equal` from `value.rs`. For two buffers this compares their current slices. For views only the selected ranges participate. Equal-key updates replace a map value in place; keys and set members are not replaced. Snapshots copy the outer sequence only.

## Decision

Use the checked key or element type, not the receiver word, a value's spelling or its contents. In `wang-aot/src/lib.rs`, the only use of `slot_tag` is through `coll_key_tag`:

- `list_method`: list, array and read-only list `Contains` → `wang_list_contains`.
- `map_method`: `Set`, `Get`, `GetOr`, `Remove`, `Has` → `t_map_find`. The value slot is never part of key equality.
- `set_method`: `Add` and `Has` use `wang_list_contains`; `Remove` compares slots directly. Clear, size and snapshot operations take no tag.

The C helpers above all end at `t_slot_eq` in `runtime_types.c`. Its tag 1 compares length and the indicated raw bytes, not the capacity or an implicit terminator. The freestanding path loops up to the length, and the hosted path uses an equal-length byte comparison. In `bytes_runtime.inc`, owning buffers use the same header, whole views use that header directly, and subviews already carry the adjusted data address and window length. No sorting, decoding, retention, printing or serialization is involved. JSON, mock keys and FFI do not obtain their tags through this selector.

## Constraints and cost

Only concrete `bytes` and `memview` join this existing dispatch. Erased values, raw pointers, other handles, ordinary operators, growth and scoped view lifetime checks remain unchanged. No new collection or runtime layout is exposed. The object cache already binds the compiler image. A scan of n equally sized candidates of width k can now examine n × k bytes. Applications needing stable IDs should keep keys unchanged while stored, or use a private slice copy. This does not add reindexing or canonicalization if two mutable keys later acquire identical contents.
