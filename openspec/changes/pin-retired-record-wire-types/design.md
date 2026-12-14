## Contract

An existing annotation may use named string `wire` in addition to `id` only when a class opts into a portable record. Its value is an exact WNGR1 canonical scalar name, not a language alias or evaluated expression. A dual-marked class shares this retired ID, but the wire pin belongs to record evolution and does not affect hot schema versions or values.

The old data reader validates the declared WNGR1 tag for a pinned numeric ID before decoding and discarding it. It still rejects current-version retired IDs and missing/unknown fields. Untyped legacy tombstones use their existing behavior.

Comparing published declarations checks a newly retired typed ID against the previous active field and preserves every existing typed pin exactly. Tightening an untyped tombstone to a typed one increases the schema version; only retained older declarations can confirm its original type. Raw data does not prove schema or producer provenance.

## Verification

Use the original checked scalar source to emit the existing golden bytes from a standalone Windows C process. Read it in a new pinned host, then change only the retired bool's tag to int8 and verify pinned rejection without a new handle or mutation. Legacy accepts that substituted scalar by design. Cover malformed annotations, type/tombstone history and dual hot/record semantics in focused core checks.
