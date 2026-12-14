## 1. Checker candidate

- [x] 1.1 Extract only the nested drain with the original prerequisite waits, output, announcement and gate release. Compare the exact source transformation.
- [x] 1.2 Implement the scoped callback, Ready edge and closed signal protocol with separate worker cleanup scans.
- [x] 1.3 Add focused source and cached-identity tests for both starts, wrong PC, capture storage, stale resolution, channel substitution and root bypass.

## 2. Joint gates (require actual receipts)

- [x] 2.1 Run the targeted checker, VM, cold and Win64 tests including missing publication, stale frame, failed child, admission refusal and capture cleanup.
- [x] 2.2 Verify exact output and bounded exit on source VM, source-absent ABI3 and self-linked Win64 PE using the matching runtime.
- [x] 2.3 Recheck the C2 and eight-site controls, same-source default-off separation and older archive refusal. Verify no new residual process.
