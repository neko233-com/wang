## Why

W103 verified one checked typed `Task<int32>` source VM slice. The existing Win64 native Task transport is Boolean/status-only. Do not reuse its representation to carry a signed result.

## What Changes

- Extend only the same restricted source shape to a sealed, uncached, no-plugin freestanding Win64 MSVC console EXE using the self-linker and a dedicated typed startup.
- Deliver a private status-tagged int32 only after successful wait and close of the original worker handle. A failure, cancellation, timeout or invalid scope is not a value.
- Preserve ordinary native startup and Boolean Join. Cold archive, hosted native, cached, GUI, plugin and other-target entry remain unavailable for this feature.
