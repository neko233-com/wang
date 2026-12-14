# Verification

Windows x64 on 90c40c8. The rebuilt baseline accepted an unused generic
class with a `@Deterministic` field and a `@Deterministic` method that
called an unmarked `Time.NowMs` helper. The checker reported no
diagnostics because the members were omitted. After the fix, the same
source fails with two `E_EFFECT_TARGET` diagnostics at the source
annotations, not at a generated declaration.

- `cargo test --locked --offline -p wang-core --test effect_contracts`:
  10 passed. It checks imported uninstantiated members, unimplemented
  annotations, ordinary metadata, transitive qualified clock/random
  rejection, and continued admission of a deterministic kernel in a
  cancellable task.
- Regenerated the embedded Windows runtime assets and rebuilt the CLI.
  `wang format tests/p0-deterministic-seed.test.wang --check` passed.
  Strict VM and native PE each passed 1/1, zero unsupported. Explicit
  uint32 seeds 233 and 234 after 128 steps produced 2357036393 and
  367486826 respectively in both. Repeated seed 233 matches the same
  expected value within each execution.
- The cancellation probe remains checkable. Interrupting a call
  supplies no result; it is not a different completed result. No
  scheduler changes or cross-platform determinism claim.
- Scoped and active spec validations passed. No full or cross gate.
