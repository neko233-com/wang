## 1. Local ownership

- [x] 1.1 Prove exact declaration, non-POD layout and all lexical bind, replacement and projection sites. Reject all unsupported forms before execution.
- [x] 1.2 Implement VM ownership with real handles and Win64 cleanup of current bindings, including replacement and branch exits.
- [x] 1.3 Document the exact local contract and checked diagnostics; keep any broader ownership or physical storage gate open.

## 2. Windows evidence

- [x] 2.1 Verify copy, self-assignment, lexical retention, replacement, weak expiry, branch exits, failure boundaries and precise refusals.
- [x] 2.2 Confirm logical layout, format, scoped specifications and identical source VM, cold ABI2 and self-linked PE behavior on the same Wang fixture.
