## 1. Ownership proof

- [x] 1.1 Recognize only checked scalar Option constructors on ordinary non-retaining direct observers.
- [x] 1.2 Add a Wang weak-count example and static proof controls, including incorrect constructor metadata and a retained Option layout.
- [x] 1.3 Document the normal-return boundary and its exclusions.

## 2. Focused checks

- [ ] 2.1 Run only the three new core proof tests.
- [ ] 2.2 Check the ordinary source, isolated archive and Windows x64 executable against the same output and ownership assertions.
- [ ] 2.3 Validate this change and the ownership-memory specification in strict mode.
