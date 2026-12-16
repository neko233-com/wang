## Why

Match inference gives a bare Option.None the exact scalar Option type established by a sibling. Nesting the same empty constructors in a match currently freezes their default Option<bool>, despite every nested result being empty.

## What Changes

- Allow a bounded, fully checked all-empty match subtree to adopt its siblings' exact agreed scalar Option layout.
- Preserve actual Some values, typed locals/casts, ordinary calls, conflicting carriers, and subject and guard evaluation.

## Impact

- Affected specs: type-system-generics.
- Affected code: checked match inference only; no runtime carrier or backend changes.
