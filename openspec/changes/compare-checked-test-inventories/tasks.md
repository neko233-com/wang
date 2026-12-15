## 1. Scope and source

- [x] 1.1 Specify current-only and baseline policies using checked discovery; distinguish invalid evidence, empty and skipped-only selections.
- [x] 1.2 Add the Wang-only module and CLI with literal keys and deterministic change output.
- [x] 1.3 Supply focused Wang tests, explicit before/after sources and [the local command](../../../tools/test-plan/README.md).

## 2. Focused acceptance

- [ ] 2.1 Validate this change with OpenSpec strict and run only `tools/test-plan/tests/inventory.test.wang` in strict VM and native.
- [ ] 2.2 Generate both example manifests with the actual checked public CLI. Confirm equal counts and exact differing identities; check the current-only, same, changed and genuinely empty policies.
- [ ] 2.3 Compare compact results and exits via source VM, isolated source-absent desktop archive and Win64 default self-link. Record hashes, errors, job cleanup and limits.
