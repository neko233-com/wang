# Windows verification

- Detached base: `5a224a749a76b1f9c25df0534d24528abbcb7b8e`. MSVC x64 scoped
  offline debug CLI SHA-256
  `95908B1D74D9346AA168EA35D0F1E2CB51CBC096B76CB670717256A75CEB1CA6`;
  the paired control and enabled runs use the very same executable.
- [Reproduce and inspect the 100 measured + 12 warm-up samples](../../../docs/watch-scalar-body-windows.md).
  A whole-program check still occurs on every timed edit; precisely 392
  unchanged scalar bodies replay and 109 are checked in enabled runs,
  versus 501 fresh body checks in disabled runs. Each edit is executed in
  both the watch VM and a fresh VM. No non-body publication performance claim.
- `cargo test --locked --offline -p wang-core --test parse_cache`: 9 passed.
  Warm/cold Type and Res tables agree; fresh full-project effects reject a
  changed same-signature producer while an unrelated closed body is reused.
  Exact lock or active policy changes, range shift, import origin, global
  or ownership-bearing declaration changes and weak-ref expiry fall back.
- `cargo test --locked --offline -p wang-cli --test watch_source`: 7 passed.
  No change to default source polling, VM policy publication, or user caches.
  No cross-platform/full suite or native object semantics claim.
