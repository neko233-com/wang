## Why

A restricted source check and library admission can disagree with VM preflight about a bare builtin such as `ToString`. A producer must not publish a program that its own effective module policy rules out.

## What Changes

Check bare builtin names only after genuine resolution. Reuse the checked program's builtin namespace set for VM and archive admission, including under an explicit host profile. Preserve the ABI, the meaning of `required` and the open default.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `module-gating`: make builtin admission consistent before publication or execution.

## Impact

`crates/wang-core/src/{checker,interp,wanglib}.rs` and `crates/wang-core/tests/wanglib_gate.rs`. Restricted projects that intend to use a bare builtin must allow its actual name. User functions with the same spelling do not need that permission.
