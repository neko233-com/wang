# Windows offline local path lock evidence

Exact baseline `02840b34c58cd275ef016c21bbcb797781e0f237`, verified CLI SHA-256
`0063158859F7E2FF7FBE9218EDEDC07477FB30DAF261529C88820B601370B0F4`.
Final detached Windows MSVC debug CLI SHA-256
`1D46C0F9DC65A03019741ADD5D2CB6C86A6EB77C5FB885CD6B430C16B9EB0965`.

- A tiny app imports a sibling local library by a dependency alias, loads the library's
  non-default entry, and prints `local=42`. Before the fix, healthy `get` wrote a new
  root lock with a name-only path entry. A child `wang.lock` specifying ordinary
  unsupported `version = 2` caused `check` to fail, but `get` and `get --update`
  both reported success and replaced an existing valid root lock.
- In the fixed executable, a valid graph with no effective Git edges resolves without
  creating a lock. The same child lock now produces the same unsupported-version
  message in `check`, `get` and `get --update` (all exit 1), while the root and
  child lock bytes remain unchanged. Correcting the child version lets both get
  modes succeed while retaining the existing root lock exactly. No Wang cache
  directory was created.
- `cargo test --locked --offline -p wang-cli --test local_path_lock` passed on Windows.
  It also checks absent-parent preservation on error, path precedence over an
  unused local Git alternative, and the intentional `E_STABLE_SYMBOL` refusal for a
  mutable path-specific identity.
- Scoped change and canonical package registry OpenSpec checks passed. Mixed graphs
  keep the existing record construction/order and Git pin selection. No network,
  Git migration, cross-platform tests, or other worktree writes were performed.
