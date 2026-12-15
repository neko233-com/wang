## 1. Source

- [x] Bind the two exact checked prefix operations with the original signed-offset and count rules.
- [x] Share bounds and exact access widths without changing full operations or existing Float32 behavior.
- [x] Add checker-only rejections, an integer register/COFF proof and an independent healthy packet fixture.

## 2. Evidence

- [ ] Run the three scoped Core checks and one new Win64 AOT structural unit.
- [ ] Check the same positive packet in source VM, a source-free ABI 2 archive and a real no-plugins linked PE.
- [ ] Validate the dedicated change and record what actually ran.
