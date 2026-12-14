## Why

The generated AOT asset table currently leaks checkout paths and depends on directory iteration order. A checkout contains a freestanding COFF object, not the three companion objects. A source CLI may compile and only later report an unresolved helper.

## What Changes

- Generate a relocatable, deterministic runtime-object table without changing the linker or runtime ABI.
- Surface incomplete Windows MSVC x64 object sets during Cargo builds; keep VM-only builds possible.

## Capabilities

### New Capabilities
- `runtime-asset-manifest`: compile-time object discovery and deterministic include generation.

### Modified Capabilities

None.

## Impact

Only the wang-aot build script, a dedicated helper and focused tests. No compiler provisioning, new tool invocation, runtime fallback, language syntax or public flag.
