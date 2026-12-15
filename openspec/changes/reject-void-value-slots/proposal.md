## Why

A static recovery type was escaping without a diagnostic: nested `void` declarations and inferred arrays of no-result calls could return `Type::Error` before any error was reported. Erasing `void` into `any` could also hide an uninitialized result inside a field, allocation or branch. Neither is an Optional.

## What changes

- Validate stored types and produced values before recovery, erasure or wrapping.
- Preserve real values, standalone calls and the existing implicit script echo of a no-result call.
- Use one focused checker corpus and one ordinary Wang consumer for complete and incomplete paths.

## Impact

This is a source-level rejection of invalid storage, not a representation or parser change. No syntax, runtime, editor grammar, library export, target ABI, archive layout or dynamic sentinel changes. Arbitrary `Option<T>`, optional containers and general dynamic initialization proofs are not part of this change.
