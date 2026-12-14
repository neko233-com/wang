## Boundary

The CLI owns a native test runtime session. Only a host x64 musl build
without plugins or generated C thunks can use it, and only with the
default native GCC. The session records the actual driver, cc1, assembler
and environment, and preprocesses the exact C inputs once with the
existing flags. Both products must be valid x64 ELF relocatable objects
before the synchronized session publishes their read-only paths.

The fresh temporary directory is process-owned. Existing cache entries
are never accepted into the session. A tool or environment change,
missing compiler, generated thunk or unverified object causes the
existing per-file path to be used. Project checks, Wang codegen, static
linker options, per-file execution and diagnostics are untouched.
