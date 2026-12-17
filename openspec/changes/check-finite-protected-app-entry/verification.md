# Windows x64/MSVC observation: private finite protected App

Source and fixture inputs were tested at `f41ddcbbcbb8b1f5bfc80b043d75da73ad79d455`
(tree `ca83d902b08faffafdfb5a77ba83bd5c127fce47`) on Foshan. The opt-in
`publisher-archives` Core artifact was used in two separate bounded
Win64 Jobs, one per exact ignored selector:

- `phase_provision_finite_app`: provision two held encrypted archive
  inputs A (555 bytes) and B (556 bytes); the runner retained independent
  SHA-256 pins for both.
- `phase_run_finite_app`: one exclusive idle in-memory App owner first
  committed A and ran actual Wang `main` to `42`. It authenticated and
  hot-replaced A with B, then ran B's `main` to `47`: B's increment
  acted on A's retained slot, not B's cold initializer. A higher
  authenticated metadata-only reissue of the exact B image (sequence 43)
  preserved the original installed checked project and ran to `52`.
  The exact current record was 112 bytes.

The checks refused duplicate dispatch for the same sequence, equal/older
offers, AEAD tampering, and a signed newer candidate with the wrong hot
slot. Refusals did not replace the authenticated current record. Both App
test processes exited naturally with code 0, both streams reached EOF,
and the Jobs were empty. This does not infer that toolchain preparation
had the same lifecycle. No general scratch cleanup is claimed here.

This proves a private VM experiment with a controlled test provider and
synthetic credentials, not a shipping trust provider or credentials. The
short current-record transaction ends before running Wang code; the
one-dispatch counter belongs to the same in-memory owner only. This is
not atomic check-and-dispatch across processes, durable dispatch
counting, enrolled restart execution, authorized rollback, power-loss
recovery, default CLI/SDK, native ROLE/ON, general protection, or
Windows/cross-platform sign-off.
