## Why

An explicit readonly generic class tuple already names the exact integer field type, but an untyped integer still defaults to int32 or int64 before that exact type is checked. This needlessly requires a separately typed binding for small constants.

## What Changes

- Check a bare integer literal with the explicit integer slot's ordinary range rules.
- Keep order, nominal specialization, inferred calls, exact nonliteral types and unsupported execution routes unchanged.

## Capabilities

- Modified: `type-system-generics`.
