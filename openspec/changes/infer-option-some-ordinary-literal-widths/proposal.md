## Why

A plain scalar literal and the same literal in an inferred Option.Some currently settle differently. Wide signed values are forced into int32 and decimal literals are refused even though existing Option layouts already represent them.

## What Changes

- Use ordinary literal settlement for Option.Some without an outer Option type.
- Preserve explicit and already typed payload rules and all existing carriers.

## Impact

- Affected specs: type-system-generics.
- Affected code: the scalar Option constructor checker only.
