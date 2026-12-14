## 1. Frame-local ownership

- [x] 1.1 Define explicit End storage release, other owners and limits of the claim.
- [x] 1.2 Detach the dead frame's slots and release them outside both borrows.
- [x] 1.3 Replace synthetic direct-vector counts with real VM allocations, alias and lifetime assertions.
- [x] 1.4 Add the Wang growth and repeated End control without changing output.

## 2. Windows focused verification

- [ ] 2.1 Verify true VM slot capacity and owners; check existing ended-access diagnostics without executing rejected cases.
- [ ] 2.2 Compare the integer frame fixture through source, isolated cold archive and self-linked Windows x64 PE. Keep VM memory and platform smokes separate from the native claim.
- [ ] 2.3 Check only the affected specs, fixture formatting and changed diff.
