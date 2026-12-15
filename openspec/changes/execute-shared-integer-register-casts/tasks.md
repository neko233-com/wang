## 1. Source

- [x] 1.1 Lower and verify the exact checked explicit integer cast.
- [x] 1.2 Execute the op through the existing VM and Win64 graph paths.
- [x] 1.3 Add a normal consumer, verifier/CLIF checks and structured fallback controls.

## 2. Targeted Windows verification

- [ ] 2.1 Run the exact expanded scalar cast and prior fallback cases.
- [ ] 2.2 Match the normal consumer on source execution, isolated ABI 2 cold
  execution and an actual plugin-free Win64 PE.
- [ ] 2.3 Validate the scoped change and the synchronized foundation contract.
