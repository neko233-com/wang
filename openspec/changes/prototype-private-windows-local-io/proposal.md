## Why

At 5a2741b, wrapping `Io.ReadLine()` in ordinary `async fn` still blocks a VM worker: cancelling a gated read leaves it pending, and releasing the input afterward lets the worker print the late line. Default self-linked Cranelift rejects the builtin. Do not change console semantics to paper over this gap. Start with a private, bounded local Windows completion proof.

## What Changes

- Authenticate two non-inherited ends of a process-local pipe before publishing a Task. Callers cannot provide or read a pipe name or OS handle.
- Use one lazy I/O completion port (IOCP) reactor per test VM scheduler or freestanding probe to retire pinned one-byte reads. Feed the existing Task terminal, parent and resumable-wake machinery rather than creating another worker queue.
- Prove normal, inherited-abort and late-success cancellation paths, exact owned-resource drain, idle restart and physical Windows thread use.
- No public Wang declaration, production COFF or link behavior, ambient console mutation, or new hosted/cross-target support.

## Capabilities

### Modified Capabilities

- async-await: private host-completion prototype only; does not implement public async I/O.

## Impact

Windows x86-64 MSVC tests and an explicit probe build only. The fixture controller performs the authenticated writes; a public checked transport, cancellation-safe write ownership, and recovery from infrastructure failure remain separate requirements.