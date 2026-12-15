# Compare local package graphs across checkouts

Use `wang package-graph . --portable --json` from the directory containing an explicit `wang.toml`. You can also pass that directory and an existing `--profile`. The command writes the versioned `wang-package-graph/portable-1` document to stdout, without building or running the project.

- Local module identity is the pair of a slash-separated package root relative to the selected package and a file path relative to that package. The top package root is `.`. An embedded module instead has a separate identity variant and its registered file.
- Packages, modules, aliases and declared package edges are sorted by these structured identities or names. Two packages with the same declared name are still distinct. A new import cannot renumber unrelated nodes. The graph records resolved aliases separately from declared package names; a relative-file alias is not a package edge.
- A package's SHA-256 refers to the lock bytes consumed in that same check, or is null when there was no lock. This is not a package signature, source or build fingerprint, proof of a Git revision, or approval to execute anything. Graph identity follows locations inside the checkout; moving a file within the tree changes its identity.

Only reachable embedded packages and ordinary path inputs inside the selected tree may be read. An outside, redirected or Git dependency is not resolved by this mode. A failed check returns exit 1, typed diagnostics with safe relative locations where available, and no partial graph. The ordinary non-portable `package-graph` output remains `wang-package-graph/1`.
