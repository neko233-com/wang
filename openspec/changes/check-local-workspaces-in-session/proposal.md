## Why

Editors can stream checked changes for one package, but must manage a separate process per member or rerun ordinary workspace checks. Same-name members need the relative identities already used by the local workspace catalog and build plan.

## What Changes

- Extend the bounded check session to a fixed, trusted local workspace through `--all`. Keep the existing frame transport and standalone behavior.
- Check each current member with the same reusable frontend, report current results by relative member identity, and require restart instead of binding a different workspace or member set.
- Admit member paths and dependency/source/config reads before entering them. No execution or new authority.

## Impact

- Specs: tooling-lsp.
- CLI editor session, opt-in local workspace discovery and source loader gates, and a bounded editor transcript fixture.
- This is not an atomic filesystem snapshot, a sandbox against concurrent path changes, or a change to ordinary package/workspace discovery.
