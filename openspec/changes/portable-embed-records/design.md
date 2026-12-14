## Design

Use a separate record ID/version and the shared declaration parser for numeric field IDs and tombstones. Keep the hot transaction preflight unchanged. A Rust release comparison validates the explicit evolution between two checked sources; wire bytes do not prove their own schema history.

Encode canonical bounded LE and UTF-8 by stable numeric IDs and sized type tags. Compare the expected current descriptor, only accepting older shapes with complete remaining fields and explicit tombstones. Reject future writers and missing required values, including fields that have hot defaults.

In the C ABI, export uses caller-owned bytes and an exact checked global lookup. Import validates into temporary data and only registers the new class after success; callers apply it explicitly. Owned files: record codec/schema helper and two additive embedding exports, C header and independent tests. No language dispatcher or old C ABI layouts changed.
