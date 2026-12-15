## Context

A numeric generation is local to a session. A digest identifies input bytes,
not authority, live values or the readiness of the owner. A function's graph
index or current spelling is not a durable contract either.

## Decisions

1. `wang_core::interp::verified::TrustedSnapshot::new` owns a manifest string
   and a list of relative name/source pairs. Reject noncanonical virtual names
   before normalization: no empty, dot or parent component, control character,
   backslash, colon or missing .wang basename. The private driver variant
   accepts only exact reachable supplied files, preserving existing depth and
   checker limits. Neither package links nor embedded or filesystem fallback
   participate. Existing linked loaders keep their original behavior.
2. Hash the domain `WANG-TRUSTED-SNAPSHOT` followed by byte 1 and little-endian
   u64 length-prefixed byte strings: raw manifest first, then name and source
   per file sorted by name. This diagnostic revision is independent of wsym1,
   signature comparison and hot schema checks. The supplied namespace is
   trusted by the owner, not authenticated by Git or a signature.
3. Open via `VerifiedHotSession::open(host, snapshot)`. The same checked graph
   feeds declaration validation and execution. Only checked public top-level
   @WangSymbol Wang functions with bodies, no type parameters, no take/var
   parameters and no async or extern binding become services. Require at least
   one. Retain the original wpkg1/wsym1 domains, package namespace/version and
   relative module path. The existing disk query still verifies its own lock
   and exact file bytes. A snapshot cannot serve as disk provenance.
4. `symbols()` lists stable IDs. `call(id, args)` checks arity and exact bool,
   signed/unsigned integer width, float width or owned string before VM entry.
   Void is a result only. Installed calls execute with the host's ordinary
   authority. This is not a sandbox, I/O rollback or a guarantee of termination.
5. `prepare(snapshot)` performs no execution. Require all old service contracts,
   unchanged relative entry and every prior hot (module, name, type, mutability)
   tuple. Ordinary globals reset on commit. All globals are scalar with no
   initializer or a direct, non-interpolated literal. Reuse default module
   policy (all lists empty is open, deny subtracts from allow) and reject
   widening. An empty effective set under a nondefault policy remains closed.
6. `commit(proposal)` consumes the opaque proposal. Weak allocation witnesses
   must still match this session and its installed program, even when repeating
   identical bytes. Only an exclusive idle owner can commit. A named call
   finishes on its installed graph, including the existing VM drain. Read live
   state at commit, not prepare. The VM's original policy, schema and staged
   install remain authoritative. After success only metadata moves remain;
   `generation()` reports the sequence and revision, never a publication permit.

## Scope and rollback

This is a synchronous single-owner path. It adds no public VM mutation escape
hatch, mailbox, archive trust, loader for host directories, C ABI entry,
native plugin replacement or concurrent interruption. Existing Task/reload
restrictions still apply. Removing the opt-in module and private input adapter
does not require migrating a stored format.
