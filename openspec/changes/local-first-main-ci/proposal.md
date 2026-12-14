## Why

Routine pushes must not consume hosted CI quota. The Wang maintainer chose NEKO233 and Kiri as the default evidence providers.

## What Changes

- Run Windows x64 and Linux x86_64 musl gates locally against the exact candidate.
- Make hosted development and editor workflows opt-in; keep explicit release workflows separate.

## Impact

Developer and review workflow only. Compiler, VM, embedding ABI and formal release matrix are unchanged.
