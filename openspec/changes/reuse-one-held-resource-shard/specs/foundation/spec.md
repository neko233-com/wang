## ADDED Requirements

### Requirement: Opt-in local resource range session

A Win64 MSVC local read session MUST borrow an explicitly pinned reader,
recheck directory custody plus exact persisted root and selected catalog
page for each admitted request, and hold at most one verified shard with
one transient replacement. The fixed per-session verification budget MUST
be checked before opening the selected shard. There MUST NOT be a writer
lock, automatic receipt refresh, new store write, payload-byte cache or
change to the default one-shot API or CLI behavior.

#### Scenario: Two ranges in the same immutable shard

- GIVEN a valid nonempty range and then another range in its exact pinned shard
- WHEN the session retains the same read-only, no-follow disk handle and its identity is valid
- THEN the second range only seeks and reads on the held handle without reopening or rehashing
- AND the results report VerifiedNow with verified bytes, then ReusedHeld with zero hash bytes

#### Scenario: Invalid range, failed candidate or held fault

- GIVEN a zero-length valid request, a refused range, a distinct missing or corrupt shard, or an incumbent handle fault
- WHEN a session performs the request
- THEN a valid empty range reports NoPayload without touching payload
- AND a refusal emits no partial result, a failed distinct candidate preserves the incumbent, and an incumbent handle fault clears it

#### Scenario: Explicit handle release

- GIVEN a live held session in a cooperating local store
- WHEN the caller clears or drops it
- THEN held payload custody is released without writing to the store
- AND any later nonempty read without a retained handle verifies again
