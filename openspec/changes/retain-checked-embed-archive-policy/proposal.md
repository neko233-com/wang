## Why

Checked C Embed currently verifies each ordinary ABI2 archive but does not retain its baked module policy when installing the program. A hot handoff should carry the same effective policy as its checked program.

## What Changes

- Add an opaque Core install packet bound to actual Embed archive validation and the existing host embedded-package check.
- In an engine initialized with a nonempty checked package ceiling, commit the effective archive module set with its program. Reject later widening before candidate initialization. Source evaluation does not reset the installed policy.
- Preserve legacy and checked zero-count behavior, C ABI, per-image validation, and the distinction between preflight and initializer failure. This does not turn the package allowlist into an FS or builtin-host sandbox.

## Impact

- Affected spec: module-gating.
- Affected code: Core archive admission and transactional VM install, C Embed engine adapter.
- Source fixtures use normally encoded small archives; no Task, native, external callback or file effects.
