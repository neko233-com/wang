## 1. Design snapshot

- [x] 1.1 Inspect all six B controls. Group the three two-PC inputs and record the deferred dependencies.
- [x] 1.2 Agree the site lookup, capture matrix, masks and private delivery split with VM and Win64 implementers.
- [x] 1.3 Freeze three migrated inputs and compare them against the unchanged controls using the read-only audit.
- [x] 1.4 Implement PC-specific projection IDs, a shared spill/ownership pass and the failure-closure walk. Add focused graph-mutation and spill-boundary tests.

## 2. Required runtime and integration evidence

- [x] 2.1 Prove checked PC-specific operations, immutable spill bindings and complete failure closure. Reject altered IDs, masks, owners, guards, extra sites, aliases, hidden calls and legacy substitutions.
- [x] 2.2 Bind the VM and matching Win64 object to authenticated per-PC terminals without occupying any spill. Exercise wrong-route controls, duplicate tickets, full-slot sentinels and invalid PCs before body execution.
- [x] 2.3 Run the scoped Windows source, cold archive and default PE groups, including cancellation, drain, failure and bounded external worker gates. Retain A, legacy Join, deadline and produced-int32 controls.
- [ ] 2.4 Address the distinct B2/B3 entry, dependency and capacity requirements separately. Do not mark group B complete from B1 evidence.
