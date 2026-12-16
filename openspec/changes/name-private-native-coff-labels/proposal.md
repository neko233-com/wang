## Why

A clean standalone Windows build can omit recognizable names for specifically
eligible private functions without replacing the native toolchain or changing
how a Wang program runs.

## What Changes

- Add an explicit Rust AOT API for deterministic private COFF labels on an
  ordinary uncached Win64 standalone console build. Existing APIs keep names.
- Rename only eligible ordinary non-public source functions already emitted
  with Local linkage. Preserve import, export, entry, runtime and stable
  compiler identities and refuse reserved namespace conflicts.
- Verify the actual emitted COFF before writing outputs. Do not expose a
  source-to-label map, add a CLI switch, or imply linked image secrecy.

## Capabilities

### Modified Capabilities

- `foundation`: Qualify opt-in deterministic private native labels.

## Impact

Ordinary self-linked Win64 AOT only. No VM/archive/hot/hosted or cache
configuration changes, new optimizer, packing, or metadata-obscuring pass.
