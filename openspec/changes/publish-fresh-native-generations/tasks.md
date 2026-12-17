## 1. Implementation

- [x] Gate explicit opt-in and publish only a complete fresh Win64 directory.
- [x] Add a real targeted CLI witness and test-only late commit witness.
- [x] Bind ordinary local App publication to an actual staged Win64 GUI image and App/bin-aot metadata.

## 2. Verification

- [ ] Run the scoped Windows Console/GUI packaging CLI and header/late-commit unit cases with the dedicated strict change. Verify real PE/COFF/pack outputs and unchanged prior file bytes and identities. Keep the Console case build-only; the tiny GUI case independently selects App A, App B and App A again in bounded detached Windows Jobs.
