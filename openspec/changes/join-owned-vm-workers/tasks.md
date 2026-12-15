## 1. Owned lifecycle

- [x] Preserve a non-cloneable terminal owner and collect ordinary OS worker handles.
- [x] Drain the accepted graph before disconnect and join outside the pool gate.
- [x] Add finite checked descendant, timer, and empty-VM cases.

## 2. Windows verification

- [ ] Run the one focused VM group and record actual thread and task results.
- [ ] Validate only this change and its canonical specification with strict checks.

## 3. Separate scope

- [ ] Design the native host/loader boundary for uncertain history; no module unload in this slice.