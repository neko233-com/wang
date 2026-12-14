## 1. Implementation

- [x] Bind explicit public marks to actual manifests, canonical modules and versioned checked package origin.
- [x] Reuse the checker and verify real lock/cache provenance without mutating it.
- [x] Separate durable query protocol from local keys and reject provenance-less archives.

## 2. Verification

- [x] Test two checkout roots, alias/ordering/rename, repeated package names, versions and actual local Git commits.
- [x] Verify query refusal for invalid declarations, ambiguous or dirty lock/cache state, path-only dependencies and archive metadata.
- [x] Document and validate the V1 source-only protocol.
