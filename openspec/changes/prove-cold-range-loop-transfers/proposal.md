## Why

The bounded cold-prefix proof handles signed 64-bit literal ranges, but ordinary small literal ranges infer `int32`. It also loses the whole prefix at an ordinary break or continue even when the checked loop has a known destination and the remaining path is provable.

## What Changes

- Follow the same exclusive checked Range for signed `int32` and `int64`, preserving the existing root budget.
- Preserve the actual branch, scope, return and exact matching loop transfer, without inferring an index value or making an effect exemption.
- Keep unsupported roots unproved and the existing cold-order diagnostic on a newly proved premature read.

## Capabilities

### Modified Capabilities

- `language-core`: normal bounded cold Range control flow in the shared checker proof.

## Impact

This changes only which cold reads the checker can prove. No change to ordinary VM or native execution, public API, syntax, representation or ABI.
