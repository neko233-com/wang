## Why

Ordinary signed counted loops with scalar locals still execute via the structured VM. Route this mainstream case through the existing private checked register executor without changing source/native semantics.

## What Changes

- Add checked signed int64 exclusive ranges, local scalar stores, and lexically checked range transfers to the private execution tier.
- Require a verified range induction edge and a converged, typed definite-write proof. Do not add arbitrary backward branches or a bytecode interface.
- Keep existing watch, task, constant-evaluation, and unsupported-source policy. Verify source and archive dispatch and exact Windows PE behavior.

## Capabilities

### Modified Capabilities

- `foundation`: privately execute the proven counted control-flow and local mutation subset.

## Impact

W1: private wang-core IR lowering, verifier and VM; Wang/host regressions and scoped docs. No checker, parser, Cranelift, native runtime, packaging, or existing archive format changes.
