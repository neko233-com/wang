## 1. Implementation

- [x] 1.1 Defer async signature checks until class fields are resolved; retain source locations.
- [x] 1.2 Compute the seeded class closure and inspect structural carriers, including implicit self.
- [x] 1.3 Reuse the closure in expression checking and add check-only controls.

## 2. Verification

- [ ] 2.1 Check structural, nominal, cyclic, imported and receiver cases with exact source spans.
- [ ] 2.2 Confirm the neighboring direct-view checks still report the same code and locations.
- [ ] 2.3 Validate the scoped specification and record the measured limits.
