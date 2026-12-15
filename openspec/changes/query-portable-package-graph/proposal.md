## Why

Local package graph IDs currently describe a single check. Inserting a dependency can renumber existing nodes, and an outside path package has no checkout-relative root. CI and editor tools need identities they can carry between comparisons, without switching to a build, resolver, or network operation.

## What changes

- Add the opt-in `wang package-graph . --portable --json` and its separately versioned output.
- Project the same checked in-root snapshot into ordered checkout-relative package/module identities, checked import edges and consumed lock hashes.
- Leave `wang-package-graph/1` unchanged. The new report does not establish contents, authorization or binary reproducibility.
