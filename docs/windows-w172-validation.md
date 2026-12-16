# W172: Opt-in exact workspaces and signed literal view provenance

Workspace discovery now accepts an exact mode in the workspace's `wang.project.toml`:

```toml
[workspace]
members = [".", "packages/gameplay"]
recursive = false
```

In this mode each selected directory must have its own direct `wang.toml`. Discovery does not descend into child packages or resource trees, and it does not synthesize a missing package or fall back to a parent manifest. A final-segment glob can still enumerate its immediate parent. The default remains recursive. The scoped Windows fixture verifies both exact and legacy behavior, deduplication, and rejection of malformed, absent and outside selections. It validates the shared discovery path, not an end-to-end CLI build.

The separate regression originally withheld in W171 now passes for both -1 and the minimum signed int32. Only the checked direct negated literal is admitted into the narrow metadata proof; the raw view remains rejected in an async carrier, and the synchronous raw and async-owned-copy controls continue to work.

The two Foshan test processes overlapped by 41.3801 ms. Both exited naturally with code zero, complete EOF and no remaining processes. Three owned empty scratch directories were verified and removed. No large or sparse files, full Windows regression, cross-platform check or hosted CI ran.
