## Why

A failed VM hot-reload candidate can restore Wang globals yet leave an incumbent atomic cell changed. The atomic registry is shared and is not rolled back with the candidate.

## What Changes

Refuse ordered atomic allocation, store and read-modify-write operations during provisional hot initialization, before touching the shared registry or cell. Atomic loads remain allowed. Cold initialization and post-commit operations keep the existing semantics.

## Scope

This concerns checked VM atomics only. It does not change memory orders, other synchronization primitives, native sessions or general rollback.
