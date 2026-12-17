# Optional protected App session for Win64 C hosts

Build `wang-embed` for Windows x64 MSVC with `protected-app-v1`. Link or
resolve the versioned `wang_embed_protected_session_v1` symbol using
[`wang_protected_app.h`](../examples/embed/wang_protected_app.h). This is a
separate, opt-in C boundary. `wang_embed.h`, ordinary engine functions, CLI
defaults, and native ROLE/ON are unchanged.

## Prepare a finite release before deploying

A Windows x64 MSVC Rust publisher can enable Wang Core's
`publisher-archives` and call
`interp::trusted_activation::prepare_finite_app_release` with the exact
ordinary App archive bytes, a nonzero release sequence, and explicitly
chosen signed or encrypted protection. Wang checks the consumer's 16 KiB
wire budget, ordinary App archive, no capabilities, and the identical
finite entry contract before handing the canonical Ed25519 message to
your detached signer callback. The signer returns a 64-byte signature;
Wang independently checks it under the configured public verifier before
returning any wire. Encrypted mode also requires an externally provisioned
recipient key and never returns a signed-only artifact on failure. No key
locations, signing tools, storage, or networks are selected by Wang.

This API returns bytes, not a release or provisioning decision: your
publisher must authorize each release and retain that exact artifact.
Use the digest of those exact returned bytes for separately authorized
bootstrap enrollment. Resealing creates another randomized wire, not a
substitute for the pinned first package. There is no implicit CLI or
native executable encryption, and this finite producer cannot prepare
general game archives.

## Provision the deployment first

Your client supplies the pinned Ed25519 **public** verifier, exact product
and channel, and an independent deployment profile and trusted provider.
Encrypted transport additionally binds an externally provisioned recipient,
epoch, nonsecret credential ID and scoped 32-byte secret. Give this API no
signing key. It reads no default files, credential stores or environment for
this purpose, and prints no secrets; do not load keys selected by an archive
header. Treat secrets in the process as sensitive; no reliable memory
erasure or anti-extraction claim is made.

Before provisioning the provider slot, use
`wang_embed_protected_deployment_binding_v1` with the same V1 public
configuration and an exact 32-byte output buffer. It produces the same
opaque lookup identity that the session passes to `acquire`. Encrypted
configuration includes the public recipient, epoch and credential ID but
the helper needs no root secret. It does not inspect an archive, call the
provider, authenticate a client, or create or update a slot. On refusal it
leaves the output untouched. Establish trust and provision the slot
independently; never accept unknown bindings merely because they were derived.

The provider is part of the trusted deployment, not convenience storage.
It acquires the specified binding through its own authenticated authority
and keeps a unique fence for the complete session. It persists already
enrolled bytes without rollback or overwrite and conditionally replaces the
whole slot under one transaction. Test fixtures and mutable local files
alone do not establish production anti-rollback. Missing and corrupt slots
are errors, not a portable way to reset the application. A startup offer is
allowed only for explicitly Fresh with an independently provisioned SHA-256.

## Drive one finite owner

The caller drives one thread synchronously through `RUN`, `OFFER` or
`END`. The driver can wait for host input outside the provider transaction,
and never receives an engine pointer. Wang calls no driver or other host
code inside the actual Wang frame. Provider reads and input offers are
capped at 16 KiB, including pinned installed-wire reads. The finite App is
the same closed zero-argument Int32 entry over one matching hot Int32
slot: one small literal addition and return, no capabilities, workers,
async, host services, callbacks or ordinary raw archive loading.

A valid newer offer preserves the permitted hot slot and runs the new
checked entry using that retained value when the caller asks. An authenticated
reissue of an identical image keeps the original checked program. A known
refusal (including older/equal release, authentication or bad frame) does
not select that offer. An unresolved observation or commit quarantines and
stops; it is not safe to continue an older program automatically. There is
no lower-version rollback operation or signed-app authorization override.

Enrolled startup rereads and reauthenticates the exact installed wire
from the authoritative record; pass no bootstrap bytes. This creates a
new cold instance of the installed program, not a restore of application
RAM. There is one execution per sequence **inside the same owner**;
the short observed-slot transaction ends before entry, not an atomic or
durable dispatch counter across instances. Durable state restore, a
production trust-service implementation and generic game/runtime support
are separate work.

## Prepared exact Windows opt-in gate (not run)

The ignored Core test `emit_protected_c_session_inputs` emits only
synthetic fixture material for an independent bounded runner. Do not use
its key or input emitter outside the test. Compile one C fixture
[`protected_app_session_v1.c`](../crates/wang-embed/tests/fixtures/protected_app_session_v1.c)
with assertions enabled and the same-source optional DLL/header/import
library. Use independent Jobs and preserve process retirement evidence.
No external authority, network, production secret or seeded real App store.

For the two C processes, send one lowercase hex field per stdin line in
this exact order: profile, public, credential, fixture_secret, binding,
a_pin, b_pin, a, b. Close stdin at frame end. The outer runner retains
these immutable test inputs and independently pins the first process's
exact successful record; the trusted test host isn't a default provider.

1. `transition` opens Fresh A and runs actual Wang `main` to 42. It
   refuses same-sequence duplicate dispatch and tampered B; commits
   valid B notwithstanding its deliberately lost acknowledgement, then
   rejects old A and runs actual B to 47. Before reporting the reload,
   the fixture requires re-observation of the exact enrolled slot and a
   complete reread of B's immutable wire in the same transaction. Read its single
   `WANG_PROTECTED_C_TRANSITION/1 A=42 B=47 record=<hex>` line; retain that
   exact 112-byte record independently from the second process. No files
   are written by the C harness.
2. `resume` receives the same nine fields and this exact independently
   retained record as its tenth line. An unavailable provider slot and an
   otherwise successful but truncated read of B's wire each refuse without
   another commit. It then opens Enrolled B on a
   new owner and actually runs B cold to 905, not retained 47. It still
   refuses old A. Expect `WANG_PROTECTED_C_REOPEN/1 sequence=42 cold=905`.

Both children must retire naturally with exact output, two EOFs and no
owned children. Clean only the runner's held scratch/artifacts. This
prepared case does not claim Windows sign-off or approval for ROLE/ON.
