## Context

The checker and VM already handle Io.Eprintln. In the AOT backend, this is not a panic, an assertion, a logger or an operation on an imported io stream.

## Goals / Non-Goals

Preserve every byte including NUL and a trailing newline, perform one expression evaluation, and keep stdout separate. Do not add value formatting, a public ABI, new VM semantics, other targets, asynchronous I/O, console transcoding or a guarantee of ordering between streams.

## Decisions

- Keep the existing module and type gates. Resolve one internal pointer-to-void function at the first reachable call. Reject non-string values before lowering the argument. Use the normal expression path and only release direct, tracked temporary strings after the call. Returned or borrowed strings do not transfer ownership.
- Share one synchronous Windows x64 implementation between the freestanding and diagnostic hosted runtime sources. Use the actual standard error handle and WriteFile rather than a C-string function or buffered text mode. An upper bound per write avoids narrowing the logical length to DWORD. Consume only strictly positive valid counts. The final one-byte LF has no retry loop.
- A closed or failing sink has no Result contract. Stop the attempted write without turning output into a language failure. No global allocator lock is held while the OS may block.
- A missing internal `wang_` symbol is already refused by the COFF linker, not resolved from a platform DLL. Keep the source, runtime object and compiled CLI together. A rollback restores all three, not just the source.

## Risks / Trade-offs

The smoke checks redirected healthy handles, not console rendering, arbitrary stalled devices, forced short writes, concurrency, the hosted override or interleaving across streams. Neither temporary cleanup nor separate output receipts prove general allocation bounds.
