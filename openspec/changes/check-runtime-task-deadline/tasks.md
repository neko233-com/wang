## 1. Checked execution

- [x] 1.1 Require concrete int32 inputs and diagnose known out-of-range constants without hidden narrowing/erasure.
- [x] 1.2 Publish computed range rejection without a timer ticket, preserve scoped failure and expose immutable stable reason codes.
- [x] 1.3 Keep platform/hot and closed task creation guards while allowing the read-only reason query from a continuation.

## 2. Evidence

- [x] 2.1 Reproduce the old rejection and existing ordinary worker trap mismatch on exact Windows main.
- [x] 2.2 Prove exact ordinary VM/PE outputs, one operand call, both range ends, capacity reason, inherited behavior and drain.
- [x] 2.3 Check no reactor for rejected tasks, retain the bounded timer gate and normalize the embedded object.
