## Why

The successful Win64 cooked Demo3D probes use triangle meshes and 68 scalar poses. Those tests cannot show that the separate optional 2D variable-length typed sprite packet, atlas and instanced stock shader work with the same public Embed ABI.

## What Changes

- Use the exact locally pinned Demo2D Git object, official template modes and actual project stage without editing BlackEngine.
- Consume, validate and copy the real eight-value tuples using the existing ABI and present them through the unchanged hardware sprite pass.
- Verify signed facing, fractional opacity, keyboard movement and pixel changes/reset in a private hidden process.

## Capabilities

### Modified Capabilities

- `interpreter`: scope real Windows Demo2D sprite ABI evidence.

## Impact

Only independent Windows test glue and docs; no generated Wang C++, changes to BlackEngine, public ABI, install, new dependencies or rollout.
