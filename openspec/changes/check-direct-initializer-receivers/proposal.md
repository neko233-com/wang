## Why

A global initializer can call a helper with a known receiver. Passing it as
an interface parameter hides the concrete class inside the helper, even
when the argument is an immutable global built from a checked constructor.

## What Changes

- Follow that exact receiver for a single direct synchronous call and diagnose
  a required-global read through the selected method.
- Keep call sites, parameter positions, qualified types and local shadows
  distinct. Do not speculate about other implementations.

## Capabilities

### Modified Capabilities

- `language-core`: global readiness through a direct interface parameter.

## Impact

Previously missed forward reads can now fail checking. Declare the required
value earlier or defer the call until entry. No grammar, ABI, executable IR,
dispatch, archive format or backend changes.
