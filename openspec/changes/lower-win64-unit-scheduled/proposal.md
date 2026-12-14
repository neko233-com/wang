## Why

A four-trip Unit wait may select right twice, then left twice. Its second invocation is a discarded result in a private plain Task parent. A parity shortcut would observe the wrong task; using a detached call or mistaking the captured right operand for a child would break inherited cancellation.

## What Changes

- Admit the checked signed two-block schedule, preserving the direct parity and guarded profiles.
- Bind one discarded child to its exact launching parent without a transport channel, extra token or public launcher.
- Release the parent's context and thread on return while the existing child edge carries cancellation and failure.

## Capabilities

### Modified Capabilities

- `async-await`: opt-in Win64 scheduled Unit delivery and inherited cancellation.

## Impact

Private native lowering and freestanding runtime only. No new ABI, ordinary Task semantics, public default or archive change.
