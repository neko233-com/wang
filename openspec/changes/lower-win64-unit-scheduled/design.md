## Context

The same child has exactly two start expressions: a direct root call and one bare call in a plain, non-linked Task parent. Only the latter can consume the private child marker. The second call must wait on an independent running handle; neither returning from the parent nor cancelling its child transfers ownership of that handle.

## Decisions

Recheck the complete AsyncScheduled proof and exact expression IDs. Require a four-trip signed writer (slot 2), no break, and the immutable secondary mask 3. Use the existing repeat epoch and signed rollback. The same local child thunk enters both calls, but the private parent context and matching four concrete handles authenticate the single delegated registration under the heap lock.

Role 0x2000 reuses the reserved context tag. No channel, seed, token or Arc is involved. Only the certified ordinary callback site supplies a tagged descriptor and an unlinked worker. It requires three completed successful Tasks and a separate live third Task. Refuse a missing TLS identity before user entry; retire failed admission or cancellation without manufacturing a handoff. Once admitted, the ordinary child counter holds the parent alive without its thread or descriptor.

## Risks and validation

Distinguish an admitted failed observer from a hard refusal. Reject duplicate delegates, stale roles, aliases and mismatched descriptor words. Exercise both registration orders, parent return, inherited cancellation, independent target release and simulated TLS failures in one bounded private scheduler test. The integrated source, archive, PE and default-off checks are separate. Revert this closed profile without removing the earlier direct parity route.
