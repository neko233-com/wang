## Why

At `f87ffb16`, a typed `uint64` operand supplies context for `add(one, 2)`, but `add(one, 18446744073709551615)` fails before inference sees that context. The same inconsistency exists in reverse order. The maximum fits the declared lane; it does not fit the provisional signed literal carrier.

## What Changes

Use the existing concrete same-slot rule for a bare upper-half unsigned magnitude. Keep all other contexts and specialization identities unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `type-system-generics`: apply the direct scalar slot rule to a wide integer leaf.

## Impact

Only checked scalar call inference changes. No grammar, generic classes, IR schema, ABI, runtime, archive format or backend changes.
