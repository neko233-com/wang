## 1. Implementation

- [x] 1.1 Bind a synchronous direct writer by identity and verify all effects.
- [x] 1.2 Restrict the grant to fresh unexposed owners after both bounds.
- [x] 1.3 Share existing range guards and storage; retain the writer in native code.
- [x] 1.4 Add focused checked-source, imported writer and Wang consumer cases.

## 2. Verification

- [ ] 2.1 Check the writer and owner rejections without executing those inputs. Verify source positives including optional ownership analysis.
- [ ] 2.2 Compare a valid program through source, cold archive without loose source and self-linked Win64 PE; verify writes, range evaluation order and rebinding.
- [ ] 2.3 Check the scoped specification and record the exact measured boundary.
