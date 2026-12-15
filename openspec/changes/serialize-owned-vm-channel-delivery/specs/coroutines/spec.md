## ADDED Requirements

### Requirement: Owned VM channel delivery during root close

On Windows x64 MSVC, an authenticated ordinary VM worker MUST order each ready blocking channel dequeue and each ready blocking enqueue with spare backing storage against its owning root's close. Close winning MUST leave the queue unchanged by that operation and return the existing cancellation error. An already committed transfer MUST not be undone.

#### Scenario: Close wins before the waiting operation can commit
- **WHEN** the root has published close, then an independent peer makes a slot or value available to the waiting worker
- **THEN** the canceled worker neither appends nor removes a value and does not close or notify the channel on behalf of that operation
- **AND** the independent peer still observes its normal FIFO behavior

#### Scenario: The transfer commits before close
- **WHEN** an eligible ordinary worker finishes the transfer before its ledger closes
- **THEN** the queue keeps that transfer exactly once; a later close does not revoke it

#### Scenario: A blocking enqueue would grow the backing deque
- **WHEN** the ready enqueue has no spare backing storage, or the caller lacks the exact ordinary-worker authority
- **THEN** this rule does not change the legacy operation, and does not reserve storage in advance
