## Decision

The API takes a `bytes` value and an `int64` index. Arguments are evaluated once left to right, then one VM slice lookup or one native byte opcode checks bounds before reading. This leaves mandatory trapping reads unchanged and tests the exact full signed index without narrowing. The opcode uses the compiler's checked Some tag and the observed unsigned byte; no heap result or retained buffer descriptor is required. The VM uses the existing scalar sum constructor. Bytes namespace configuration and pruning apply.

A Wang wrapper using Len and Get can express a similar convenience, but uses two separate byte operations and Len's narrower return type. The new primitive observes the original buffer length and byte in one operation without temporary buffers. No thread-sharing or synchronization guarantee is added.

## Not doing

Channel nonblocking typed receive needs both synchronized presence and payload identity. VM permits erased Channel casts by handle name, and the native channel's untyped I64 ring reserves neither a Boolean identity nor a disjoint marker. Returning an erased payload, testing its value as presence, or reading twice would not establish the typed contract. That work is separate. No new operation on memview, no widening of sum escape rules, and no new public C or embedding API.
