## 1. Full-width checked integer literals

- [x] 1.1 Reproduce decimal/hex uint64 and signed minimum lexer failures in the exact Windows baseline.
- [x] 1.2 Preserve wide magnitude in lexer/parser and require a checked uint64 context before lowering to a constant.
- [x] 1.3 Keep signed defaults and verify the exact signed minimum, invalid magnitudes and source spans.
- [x] 1.4 Pin formatter text preservation, shared typed bits, and exact VM/default Win64 PE results.
