## 1. Raw storage

- [x] Reproduce the existing numeric-cast vs raw IEEE distinction on VM and native.
- [x] Store binary32 words in one existing byte buffer and validate each operation.
- [x] Add physical payload evidence, raw bit patterns including signed zero/NaN, rejection and int32 coexistence.
- [x] Record Windows positive/rejection and OpenSpec checks.

## 2. Scope

- [x] Document no numeric bitcast or general array ABI changes in this stage.
