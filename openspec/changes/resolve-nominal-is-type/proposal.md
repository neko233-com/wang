## Why

The VM compared an object's display name and the short names of its interfaces. An affirmative class or interface probe must refer to one declaration in the checked graph, just like a nominal cast.

## What Changes

- **BREAKING**: a class or interface name shared by distinct declarations is not a valid nominal `Reflect.IsType` selector. Check literals and resolve computed names by the same rule.
- Keep ordinary value tags, the existing `Any` wildcard, opaque resource tags and `Reflect.TypeOf` display unchanged.

## Capabilities

### Modified Capabilities

- `type-system-generics`: checked declaration identity in nominal type probes.

## Impact

Checker and VM only. No new name syntax, native lowering, metadata-table precedence, ABI, persistent key or permission to reconstitute erased payloads.
