## Why

An erased native register is not a string tag. The VM inspects the actual value at a downcast, but the native compiler forwards the entire register as a string regardless of origin. An unavailable checked cast must be reported before producing a program.

## What Changes

- Permit the existing native any-to-string cast only for a string literal returned by the text materializer and forwarded as the identical function-local SSA value.
- Reject the unsupported remainder at native compilation with an actionable diagnostic. Preserve the language checker, VM and ordinary statically typed string paths.

## Capabilities

### Modified Capabilities

- `type-system-generics`: R10 records the native subset, not a new dynamic type rule.

## Impact

One native compiler source, focused lowering controls, a healthy consumer and the language reference. Existing native builds that relied on unchecked downcasts may need a concrete string or explicit VM execution. No runtime object, ABI, parser, JSON or storage migration.
