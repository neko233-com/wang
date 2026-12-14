## 1. Scope and implementation

- [x] 1.1 Trace the checker, VM host, AOT dispatch, ownership and COFF refusal boundary.
- [x] 1.2 Add Windows x64 checked string-only lowering and a length-based internal stderr writer.
- [x] 1.3 Add targeted code-object checks and one real source/cold/PE fixture. Update the user reference.

## 2. Verification

- [x] 2.1 Validate the OpenSpec change and canonical spec strictly and inspect the staged scope.
- [x] 2.2 Rebuild the exact x64 runtime, including chkstk, and the CLI. Review the selected runtime and any asset changes.
- [x] 2.3 Compare independent streams and exit codes for the three execution paths. Record the verification against exact inputs.
- [ ] 2.4 Run the separate AOT unit for import selection, non-string and module-pruning refusal. Not part of the combined CLI gate.
