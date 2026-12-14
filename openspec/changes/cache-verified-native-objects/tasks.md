## 1. Implementation

- [x] Snapshot consumed package config/lock, source graph and checked identity.
- [x] Bind the exact compiler image and current native ISA/backend flags.
- [x] Protect and validate a bounded COFF receipt, with cold fallback.
- [x] Add explicit CLI opt-in and keep linking/package evidence live.

## 2. Verification

- [x] Prove persisted hits skip codegen and use byte-identical objects.
- [x] Exercise new source, dependency, policy, profile, lock, prune and optimization inputs.
- [x] Exercise bad, foreign, incomplete or changed receipts in private fixtures.
- [ ] Run the release gate and live DPAPI smoke in an isolated Windows user profile.
