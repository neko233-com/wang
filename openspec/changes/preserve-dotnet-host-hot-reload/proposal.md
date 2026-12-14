## Why

The published C# host's `HotReload` method invokes the cold loader. Its callers lose hot state and can unintentionally install an incompatible generation.

## What Changes

- Use the existing native hot ABI from `WangEngineInstance.HotReload`.
- Keep `LoadBytecode` on the cold ABI.
- Test the wrapper against a freshly built DLL and three actual `.wanglib` archives on Windows x64.

## Capabilities

### Modified Capabilities

- `engine-runtime`: C# host wrapper must implement the native hot/cold boundary.

## Impact

No native, layout, archive, Unity device, or WebGL change. Existing callers wanting an intentional reset continue to use `LoadBytecode`.
