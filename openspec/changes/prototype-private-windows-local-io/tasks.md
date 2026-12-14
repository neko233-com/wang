## 1. Private local I/O completion proof

- [x] 1.1 Reproduce existing blocking VM read with cancellation and the default native unsupported diagnostic.
- [x] 1.2 Prove authenticated endpoint ownership, the 32-operation admission cap, real kernel success/abort packets, one scoped Task ticket per admitted read, and wait-free resumable consumption.
- [x] 1.3 Run the focused Windows VM/self-linked PE harness. Check exact PE markers, physical idle/held/drained thread identities and exact owned/process handle drain after warming the same task shape. Keep default COFF byte-identical.