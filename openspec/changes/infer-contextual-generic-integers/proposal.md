## Why

Ordinary mixed typed/literal checked generic operands currently default the literal too early. A quantized `int8` score can add `1` directly, but must materialize a typed temporary to use a checked `sum<T>`.

## What changes

An already-concrete integer argument supplies the exact type of a still-provisional integer literal in the same checked slot, independent of operand order. Keep existing exact operand/domain checks, range diagnostics, unanchored literal defaults and evaluation order. No grammar, emitter, runtime, archive or ABI changes.

## Capabilities

Extend `type-system-generics` for existing directly checked scalar specializations only.
