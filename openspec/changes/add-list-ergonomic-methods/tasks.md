## 1. Surface

- [x] Add `Add` / `AddRange` / `IsEmpty` / `Last` / `IndexOf` / `CountOf` / `RemoveAt` / `RemoveValue` / `Swap` / `Reverse` / `Fill` / `Truncate` to the checker's sequence arm with exact argument and return types.
- [x] Keep `Count` and `First` on the LINQ path; reject by-value counting through them.

## 2. Ownership and read-only contracts

- [x] Extend the `ReadOnlyList` rejection set with every new mutator.
- [x] Extend the argument-retention set so `Add`, `Fill` and `AddRange` keep the same escape rules as `Push`.

## 3. Execution

- [x] Implement every method on the reference VM with the documented empty/bounds behavior.
- [x] Implement them on native win64 through `wang_list_*` runtime entry points; declare each id in the AOT runtime table.
- [x] Refuse `IndexOf` / `CountOf` / `RemoveValue` for class elements on native win64 instead of falling back to identity comparison.

## 4. Verification

- [x] `tests/ListErgonomics.test.wang` covers every method, self-append, empty list, out-of-range `Swap`, and the `Truncate` boundaries.
- [x] The same file runs through the VM and through a real win64 PE with identical results.

## 5. Documentation

- [x] `docs/language-reference.md` documents the surface and the equality/`CountOf` split.
- [x] `PLAN.md` records the B02 partial with the exact evidence and the limits that keep B02 open.