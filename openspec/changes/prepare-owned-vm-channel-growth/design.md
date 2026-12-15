Under the existing channel slot mutex, check operands, logical readiness
and channel closure as before. Only the exact current running ordinary
Win64 StdHost worker may use the extra growth preflight. A matching own
close flag already set aborts without reserving. Otherwise a full physical
deque reserves one additional slot; there is no proactive reservation up
to configured capacity. The channel mutex is still held, but there is no
ledger lock during allocation. Nonblocking sends, unowned and other VM
paths retain their former allocation and delivery path.

For nonzero-sized SendValue, the pinned Windows toolchain's full
VecDeque push and reserve(1) both pass the same current length, extra
element count and layout to RawVec amortized growth, then fix up the old
ring through the same operation. The ordinary allocator and existing
capacity-overflow and OOM handling remain in force; this is not a new
recoverable allocation path. The fixture checks equal observed backing
capacity versus an actual unowned first send, not an allocation count.

Take the ledger only with a real spare slot, in the established
channel-to-ledger order. Revalidate exact live worker authority under the
ledger; keep it only through the allocation-free push. Both locks are
released before notifications or error handling; no new wake, callback
or condition wait is added. On a close race after preparation, reject
the transfer but do not try to undo physical backing growth. Length,
configured capacity and visible contents are unaffected by reservation.

The private unit fence exists only after the actual reserve. It drops
both locks before a bounded rendezvous, and then rechecks the same slot's
readiness and prepared capacity. Normal builds do not unlock between
preparation and the close gate.
