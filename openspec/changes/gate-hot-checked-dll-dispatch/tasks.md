## Implementation

- [x] Check the resolved DLL import effect before binding or dispatch.
- [x] Add a focused VM rollback witness using one real Win64 query and one unbound import.

## Validation

- [x] Run the exact Windows `hot_foreign_dispatch` witness.
- [x] Run `openspec validate gate-hot-checked-dll-dispatch --strict`.
