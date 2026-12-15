## 1. Product source

- [x] Bind all eight named operations to checked SimdOp values and exact packed carriers.
- [x] Encode bounded static shifts and preserve once-only operand order.
- [x] Implement exact VM words and packed default Win64 lowering without changing existing masks or floats.

## 2. Evidence

- [ ] Run the three scoped Core checks and one AMD64 compiler-level structural unit.
- [ ] Check the healthy word kernel in source VM, source-free ABI 2 and a new default Win64 PE.
- [ ] Run the dedicated strict check and record the results without broader claims.
