## 1. Source

- [x] 1.1 Serialize the specific owned ready transfers with root close at the existing ledger.
- [x] 1.2 Keep allocation, notifications, waits and application code out of the guarded queue mutation.
- [x] 1.3 Add finite, test-only race controls using independent owned endpoints.

## 2. Verification

- [x] 2.1 Run only the three new Windows VM unit probes and check cleanup separately from queue behavior.
- [ ] 2.2 Validate the dedicated OpenSpec change and its proposed canonical statement.
- [ ] 2.3 Verify the authorized live CLI scope separately if needed; do not infer it from these unit probes.
