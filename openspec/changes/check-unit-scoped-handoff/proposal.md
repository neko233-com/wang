## Why

A direct Unit start nested in a channel send has two obligations that a direct call from main cannot prove. Only the authenticated scoped parent may create this child, and the waiting caller must either receive its real observer or stop with an explicit failure. A function name or matching parameter list proves neither.

## What Changes

- Preserve the original 100-iteration scoped cancellation control. Replace only the old child launcher and Join projection, not the race, gates, parent API or consumer.
- Certify a private scoped worker, a fresh capacity-one transport and its exclusive send and receive. Resolve receiver, function reference, target and effect roles by checked expression and parameter identity.
- Require a private one-use execution permission and independent failure handling before and after committing the observer. Retain ordinary channel, task, driver and continuation behavior elsewhere.

## Capabilities

### Modified Capabilities

- `async-await`: isolated Windows scoped Unit handoff, not a general right to start tasks from send operands.

## Impact

C1 only. No token parent, resumed parent, arbitrary cross-scope transfer, new public launcher, persistent certificate, archive version or default switch. A cycle is a protocol refusal, not a fourth Unit result. The remaining scoped source controls are independent work.
