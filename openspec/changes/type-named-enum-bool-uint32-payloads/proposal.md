## Why

A game state must distinguish a sensor not sampled yet from a false sample, and accept all 32 bits of a contact-layer mask. Current named enum cases only admit int32, forcing needless reformulation.

## Scope

Keep the existing private 32-bit lane under the ordinal, and admit exactly bool and uint32 in addition to unit and int32. Preserve current source import, match, direct call, and external-boundary rules; no grammar, wire, public layout or broader payload types.
