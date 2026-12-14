## Why

`Io.Eprintln` is an existing checked builtin. The VM separates error text from normal output, but the final native dispatch only knows Print and Println. Even a string diagnostic therefore prevents a Windows x64 native build.

## What Changes

- Lower a checked string to a non-retaining, length-based Win64 stderr line writer.
- Verify the code object's imports and refusal paths, and check stdout and stderr independently for source, cold archive and the real default executable.
- Keep non-string AOT rejection, module checks, VM behavior and the public embedding ABI unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `stdlib-io`: document the limited native surface of the existing Io builtin separately from the imported handle package.

## Impact

Only the Win64 builtin path and internal runtime gain a symbol. Rebuild the freestanding runtime with the stack probe and rebuild the CLI before using it. No compiler fallback or additional host capability is introduced.
