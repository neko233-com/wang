## Why

Extension-call syntax supplies an already-checked receiver as argument zero. Direct calls already reject erasing an inferred readonly generic class to `any`; the extension route used its method lookup result without applying the same type boundary to that implicit operand.

## What Changes

- After normal extension resolution chooses a candidate, require the receiver type to match its first parameter exactly when either type contains an inferred generic class instance.
- Use the existing `E_GENERIC_CLASS_TARGET` diagnostic for a mismatch. Keep ordinary extension receivers, direct getters, extension lookup order and candidate ranking unchanged.
- Keep nominal identity tied to the qualified generic class declaration, not its short name or scalar argument alone. Scalar results from concrete getters may still be used as ordinary extension receivers.

## Capabilities

### Modified Capabilities

- `type-system-generics`: keep inferred readonly generic class identity at the implicit receiver boundary.

## Impact

No new syntax, generic receiver forms, runtime conversions, layout, ABI, or cache changes. A previously accepted extension call that crosses this type boundary now fails checking. VM source, ABI 2 source archives, and Win64 AOT use the same checker. Backend parity is a verification target, not a measured result in this change.
