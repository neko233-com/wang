## Why

The current BlackEngine save adapter relies on the retired Wang-to-C++ WValue graph. No tracked binary BES1 example was found in the checked consumer/template trees. Demonstrate an explicit independent type boundary using a real pinned game, without reading private saves or claiming compatibility.

## What Changes

- Provide a scratch-only new project-specific portable snapshot using the existing checked Windows record APIs.
- Stage unmodified pinned gameplay sources; restore them into a fresh typed session, and check subsequent frames against the writer's independent process.
- Check failure leaves an active session intact, without changing the original consumer project or its save/update behavior.

## Capabilities

### Modified Capabilities

- `interpreter`: bounded independent Windows consumer snapshot evidence.

## Impact

Test, project adapter and docs only. No public ABI changes, production deployment, external repository writes, GPU run or legacy build.
