## Design

Thread a typed Windows subsystem from the native CLI dispatch. The
freestanding linker sets the PE32+ optional header during normal emission.
Hosted MSVC links with the Windows subsystem and `mainCRTStartup`, since
the Wang object still defines `main`, not `WinMain`. Neither path rewrites
a linked binary. The runtime library, link data and Wang object are
unchanged. Cached objects are reusable across link subsystems.

## Boundaries

Only native Windows x64 MSVC app packaging selects GUI. Console is the
compatibility default for library callers, tests, and other modes; VM,
Wasm and cross targets keep their existing behavior.
