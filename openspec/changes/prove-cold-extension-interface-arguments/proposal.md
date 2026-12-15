## Why

An ordinary Wang extension and its directly called free function use the same checked source body, but cold-initialization analysis currently omits the extension's proved interface arguments. It can miss a required-global read in the selected method even with an immutable, source-proved receiver.

## What Changes

- Share the checked ordered operands between the existing free-function proof and ordinary unannotated extension calls. An extension receiver fills formal zero.
- Keep exact formal/interface and nominal source identity checks, reader/initializer notes, and the existing operand-first precedence.
- Leave annotations, hot or mutable globals, forwarded arguments and other unproved calls outside this added proof.

## Capabilities

### Modified Capabilities
- `language-core`: checked source-call equivalence for immutable interface arguments during cold initialization.

## Impact

A premature read newly proved on an extension path reports the existing `E_GLOBAL_INIT_ORDER`. No syntax, runtime, ABI or general effect-policy change.
