## Why

A global initializer can call an interface method on a previously constructed
object. A checked interface type hides the class from the call expression,
but a fixed global binding can still establish the only possible target.
Ignoring that body can allow a read before a required slot is ready.

## What Changes

- Reuse the existing global-read diagnostic for proven synchronous interface calls.
- Preserve the identity of a checked class through earlier immutable global aliases.
- Distinguish implementations and selectors without accepting a match on spelling.

## Capabilities

### Modified Capabilities

- `language-core`: global initialization readiness through a proven interface receiver.

## Impact

The shared readiness checker, language reference and focused checker inputs.
Move a required declaration before its use or defer the call to entry. No
parser, runtime dispatch, ABI, VM, emitter, archive format or policy changes.
