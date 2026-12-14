## Why

Each native test file has its own output directory. On the local x64 musl
gate this repeatedly compiles two unchanged hosted C runtime inputs even
though each worker only needs a private Wang object and executable.

## What Changes

Share verified native x64 musl GCC runtime objects within a single native
test invocation. The source, options, ABI and executable output semantics
are unchanged. Do not copy the result between processes, use a shared
persistent cache or relax any static ELF or pruning gate.
