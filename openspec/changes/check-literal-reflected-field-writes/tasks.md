## 1. Checked contract

- [x] Reproduce the accepted mismatched field write on the stable Windows VM and native executable.
- [x] Share the exact class/field identity between checker and both backend routes.
- [x] Keep unrelated reflection paths unchanged and document scope.

## 2. Verification

- [x] Verify legal typed writes, effects, missing field, readonly rejection and unchecked-value rejection in focused tests.
- [x] Check source, source archive and actual Win64 native behavior.
