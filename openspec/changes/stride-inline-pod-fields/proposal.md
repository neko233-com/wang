## Why

Fixed fields currently assume one 32-bit lane per element. Merely admitting a wider type would truncate data or overlap adjacent elements. Equal-sized records are also not interchangeable.

## What Changes

- Support uint64 and nominal POD value records as fixed field elements within the existing 16-byte limit.
- Carry the checked element interval into both constructor and projection paths; keep the array field itself non-escaping and indexable only with an in-range integer literal.
- Keep ownership, public ABI, persisted data, ordinary arrays and packed local rows separate.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `foundation`: array elements use complete child size and alignment.
- `language-core`: record fields distinguish inline POD elements from the existing local strong-member exception.
- `type-system-generics`: literal initialization, nominal type and projection rules.

## Impact

Checker, value layout, checked IR, VM and Cranelift. No new syntax, runtime export, editor token, source archive revision, hot schema or embedding ABI. Existing scalar array identities and fingerprints do not change. Older checkers reject these new source forms; reverting requires migrating users of the new fields first.
