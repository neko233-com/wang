## 1. Schema declarations and runtime

- [x] Validate annotation placement, field types, IDs and tombstones.
- [x] Compare candidate schema before initializing globals, including classes without live instances.
- [x] Migrate opted-in hot object state by field ID using the existing transaction.

## 2. Verification

- [x] Exercise a live .wanglib upgrade, alias isolation and rejected transitions.
- [x] Run the established hot reload and archive regressions and OpenSpec validation.
