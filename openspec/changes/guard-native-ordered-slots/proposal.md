## Why

The VM carries tagged values. Native ordered JSON uses packed JSON slots while ordinary maps store ordinary Wang values. Their frontend types overlap; neither a shape check nor looking inside an unknown word establishes the native representation. Both ordinary reads and ordinary writes across this boundary must stop before emission.

## What Changes

- Add a conservative native-only proof for ordered calls in synchronous local code, before both ordinary compilation and object-cache reuse.
- Require per-function checked operand certificates at lowering, keeping the existing VM, parser, C runtime and ordinary map ABI unchanged.
- **Breaking for native code:** dynamic sources and raw container aliases now need explicit ordered accessors, a text projection or an explicit VM build.

## Capabilities

### Modified Capabilities

- `json-order`: distinguish ordered slot origin from ordinary map storage in the supported native subset.

## Impact

Only `crates/wang-aot/src/{lib.rs,ordered.rs}`, a healthy source fixture, the JSON guide and this scope's specification. No new ABI, dynamic value tracer, runtime probe, dependency or platform gate.
