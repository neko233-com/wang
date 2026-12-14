# Windows Git-lock ambiguity checks

Windows x64 MSVC, Rust stable 1.100.1, base `5b7e7da874339edcfa04708467669c1f8cd80a10`. The integration fixture uses actual manifests and lock files in an exclusive temporary directory. Its package-cache home is a regular file: any cache access fails deterministically before Git can spawn. No external repository or Wang process is needed.

On the unmodified resolver, `cargo test --locked --offline -p wang-core --test ambiguous_git_lock` failed: ordinary get attempted to create the package cache (Windows error 183) instead of rejecting a duplicated key.

With the change, set `CARGO_BUILD_JOBS=2`, `CARGO_PROFILE_TEST_DEBUG=0` and run:

    cargo test --locked --offline -p wang-core --lib --test ambiguous_git_lock -- git_lock_selection_is_unambiguous_before_cache_access manifest::lock_selection:: --nocapture

- 1 selected unit test passed (100 unrelated tests filtered). Version-1 serialization refuses a pair of colliding Git records before writing. Distinct names, distinct origins and local-only records remain serializable without reordering.
- 1 integration test passed. Both row orders, identical rows and a missing commit failed before cache access for both get modes, ordinary source load and the source-watch session, with the lock unchanged. Distinct keys reached the deliberately blocked cache; path overrides loaded normally despite duplicate dormant pins.
- `openspec validate reject-ambiguous-git-lock-rows --strict` passed. The identity query shares the selector; no live remote, full Git checkout, release, cross-platform suite or whole Wang regression was exercised.
