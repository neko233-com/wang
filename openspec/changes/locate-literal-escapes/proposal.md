## Why

An error in the last escape of a long literal currently underlines its prefix too. Interpolation, multibyte text and the leading byte-string marker make that range especially misleading for tooling.

## What Changes

- Report each invalid escape at its own consumed UTF-8 byte interval in ordinary strings and byte literals.
- Keep accepted grammar, recovery text, messages, code and JSON fields unchanged.

## Capabilities

### Modified Capabilities

- `input-robustness`: precise escape locations during lexing, including interpolation subranges.

## Impact

The shared frontend and existing diagnostic consumers. No backend, layout, runtime, or editor protocol changes.
