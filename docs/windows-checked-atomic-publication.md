# Checked ordered atomic calls

The existing eight ordered Sys atomic operations for int64 and bool now use
one checked operand plan before evaluating a VM or Win64 call. The resolved
builtin identifies the operation and fixes handle/value carriers, source
order, arity, final order-string index, and existing native operation code.
A scalar handle still needs the runtime's kind lookup; the plan is not a
claim that equally typed integers are the same owner.

The original dynamic order matrix, wire result envelope, constructors, sync
wrappers, and Windows C11 bridge are unchanged. The VM uses the same operation
descriptor for its Rust atomic, including the failure-only order of CAS.
Win64 borrows the actual evaluated order string for the existing bridge; other
native platforms retain their prior generic Sys route.

Focused evidence (pending): one ordinary producer stores payload 37 relaxed,
then publishes true with a release store on its own flag. The root polls
strong AcqRel CAS(false, false); a success only writes false before publication,
and the first failure uniquely reads the true release on the same atom.
The failure order is Acquire, and the root reads the payload relaxed before
Join. A separate genuine false flag is an independent success control; it also
records the four argument effects exactly once in source order. The gate checks
stdout lines 10, 20, 30, 40, true, 37, true through source VM, stand-alone ABI2,
and the actual default Win64 PE. The wait is bounded and no retry count is
asserted. The structural gate checks the existing Windows ordered bridge.

This is not a claim about arbitrary cross-thread borrows, lock freedom,
latency, weaker architectures, or the absence of incidental backend barriers.
The happens-before argument comes from the same flag and the specified
release and CAS failure orders, not the timing or the later join.
