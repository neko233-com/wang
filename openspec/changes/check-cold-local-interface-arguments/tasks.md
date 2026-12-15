## 1. Checker

- [x] 1.1 Retain checked declaration identity with the existing lexical candidate proof.
- [x] 1.2 Add one exact-local ordinary call context per proved class, preserving previous fallback behavior.
- [x] 1.3 Add checker-only tests for read ordering, reachability, and lexical binding.

## 2. Verification

- [x] 2.1 Run only the new Windows checker test target; do not evaluate probe programs.
- [x] 2.2 Validate this dedicated spec delta independently.
- [x] 2.3 Integrate the change with the current canonical language-core contract.
