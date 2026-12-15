## 1. Implementation

- [x] 1.1 Share the existing per-root lock snapshots without changing ordinary selection.
- [x] 1.2 Enforce optional application agreement without replacing the required declaring pin.
- [x] 1.3 Document the rule and add a bounded local-only Windows consumer.

## 2. Targeted verification

- [x] 2.1 Exercise exact-origin isolation, agreement, missing/invalid pins, rejection before leaf access, data preservation and identity stability on Windows.
- [x] 2.2 Validate this change and the package-registry-git specification strictly and pin the measured scope.
