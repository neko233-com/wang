## Why

The VM associates copying with a read of the source and a write to the target. The Windows x64 dispatcher shared rename's write check, including the argument chosen for the diagnostic. The current source/archive regression does not run that branch of the native image.

## What Changes

- Require source read and target write, in that order, before either argument reaches the Win64 file resolver.
- Keep permission decisions separate from the error slot. Attribute the existing denial to the corresponding original input.
- Cover the guard in isolation and use only an authorized copy of ordinary files in actual consumers.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `stdlib-fs`: specify the ordered copy decision under the existing capability contract.

## Impact

Only the default Windows x64 filesystem dispatcher changes. No grant or operation is added. Rename, the VM, the ledger of runtime inputs, public signatures and other hosts are unchanged.
