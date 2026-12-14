## Why

A version-1 root lock records transitive commits, but checkout for a transitive edge used only the declaring directory's lock. An ordinary build could consume another installed revision while get retained the old root pin. Git leaves also escaped the independent child-lock validation performed for path packages.

## What Changes

- Select and validate application and owner pins together in ordinary get, source loading and configuration snapshots.
- Allow an explicit branch refresh to advance a root pin only to a verified tip compatible with the declaring package. Preserve the existing immutable-tag and path-override rules.
- Reject incompatible repeated visits and validate all package locks before root publication. **Breaking**: conflicting or incomplete selected Git records now require lock maintenance, not silent cache reuse.

## Capabilities

### Modified Capabilities

- `package-registry-git`: R3 graph records and R8 transitive pin selection.

## Impact

Only the Rust package resolver, loader, isolated Windows CLI fixture, specification and package guidance. No VM, code generator, object, CLI syntax, Git transport, public ABI or lock-format change.
