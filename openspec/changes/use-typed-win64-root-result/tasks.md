## 1. Local verification

- [ ] 1.1 Strictly validate this exact scoped OpenSpec change.
- [ ] 1.2 Link and run a no-plugin standalone Win64 console PE with one immutable Int32 capture and the direct observed status; assert exact signed status and empty output.
- [ ] 1.3 Verify refusal of mutable or computed captures, unrelated or computed returns, and intervening effects without an output artifact.
- [ ] 1.4 Verify existing observe/retirement gating remains the mandatory predecessor to successful status consumption.
