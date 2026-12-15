## MODIFIED Requirements

### Requirement: Owned VM channel delivery during root close

On Windows x64 MSVC, an authenticated ordinary VM worker MUST order each ready blocking or nonblocking channel dequeue or enqueue against its owning root's close. A ready enqueue that needs backing MUST observe its own close before preparing one spare slot outside the ledger gate. The final transfer MUST not allocate under the gate. Close winning MUST leave logical contents unchanged; an already committed transfer MUST not be undone.

#### Scenario: Close wins before the waiting operation can commit
- **WHEN** the root has published close, then an independent peer makes a slot or value available to the waiting worker
- **THEN** the canceled worker neither appends nor removes a value and does not close or notify the channel on behalf of that operation
- **AND** the independent peer still observes its normal FIFO behavior

#### Scenario: The transfer commits before close
- **WHEN** an eligible ordinary worker finishes the transfer before its ledger closes
- **THEN** the queue keeps that transfer exactly once; a later close does not revoke it

#### Scenario: A blocking enqueue would grow the backing deque
- **WHEN** the slot is open and logically ready but actual backing has no spare item, and owning close was not observed
- **THEN** the worker requests room for one additional item using ordinary deque growth before taking the ledger gate
- **AND** if close wins before the push it returns the existing cancellation error without publishing a value; backing grown during the race need not be undone and does not change logical capacity

#### Scenario: The channel is already closed or the worker is outside the route
- **WHEN** the channel slot was already closed when inspected for the send, or the caller is outside the exact ordinary-worker route
- **THEN** the closed slot reports the existing channel-closed error, and other callers keep their existing operation and allocation path

#### Scenario: Owning close wins before a nonblocking transfer commits
- **WHEN** an authenticated ordinary Windows x64 MSVC VM worker reaches a ready TrySend, TryReceive, TryRecv or ReceiveOr and its owning root wins the commit gate by closing first
- **THEN** there is no push or pop, channel close, or notification from that operation, and a peer can still observe the original FIFO
- **AND** TrySend returns false, TryReceive and TryRecv return their existing absent result, and ReceiveOr returns its already evaluated fallback

#### Scenario: A ready nonblocking transfer commits before its owning close
- **WHEN** that ordinary worker commits one ready nonblocking push or pop before the root publishes close
- **THEN** the queue effect is retained exactly once, a received zero is not absence, and a later close neither repeats nor undoes the transfer

#### Scenario: A nonblocking transfer is not ready
- **WHEN** TrySend finds a full or closed slot, or the nonblocking receive family finds no queued payload
- **THEN** the channel operation does not wait for readiness or allocate queue backing and reports its existing no-transfer result
- **AND** ReceiveOr still evaluates its fallback argument once in the existing argument order
