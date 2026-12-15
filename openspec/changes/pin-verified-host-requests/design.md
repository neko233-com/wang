## Caller boundary

A trusted Rust game rules host can keep one publisher at its control
boundary and hand a single-use request to a thread it already owns.
Only the immutable checked graph and typed scalar arguments transfer;
a mutable engine, runtime value, host reference, or native pointer
cannot cross. The service itself neither starts threads nor waits for
older requests.

```rust,ignore
let mut service = wang_host::open_verified_request_service(initial_snapshot)?;
let id = service.symbols().next().unwrap().to_owned();
let old = service.begin(&id, vec![Scalar::I64(7)])?;
let offer = service.prepare(updated_snapshot)?;
let (_new_generation, old_graph) = service.commit(offer)?;
// The caller can dispatch old and new leases to separate owned threads.
let (generation, value) = old.run(|| request_tick_ms)?;
let retired = old_graph.is_retired();
```

## Admission and publication

- Verify the same bounded in-memory source graph, package ID, canonical
  virtual entry, durable checked symbols and exact scalar signature.
- One publishable graph holds no runtime values and no field migration.
  The first tier has no globals at all and uses only bool/int64 values
  (or a void result). Local variables belong to each call.
- Check the complete executable graph, including private bodies, against
  the scalar allowlist. The only allowed builtin is the exact checked
  zero-argument int64 `Time.NowMs`; it obtains a value from the Rust
  caller's per-request virtual clock. The manifest can deny it. Tasks,
  external bindings, other time operations, package imports and other
  effects cannot pass. There is no StdHost or ambient clock/IO fallback.
- Reject incompatible identity/signature/policy in preparation. A
  proposal stores weak publisher/base witnesses and is consumed once.
  Commit securely compares ownership and the pinned generation, and
  only swaps the future-admission graph after checking.
- A consumed lease creates a fresh VM on the calling thread, with
  the exact selected graph and its policy. Dropping an unused lease
  also relinquishes ownership. The retirement receipt holds only an
  un-upgradeable public weak observation of the old checked graph,
  and never synchronizes or blocks a request.

## Boundaries

This is the Rust hosted stateless path, not persistent `hot var`,
C/ABI2/DLL/AOT integration, an application or network service,
authentication, or a sandbox for untrusted sources. An explicit Rust
clock is trusted caller code; it must finish under the caller's
ownership policy. No arbitrary Wang or host-code timeout, scheduler
retirement, or layout/state-migration contract is added. The existing
serial verified session, trusted stdio preview and archive owner/cold
roles remain separate.

## Focused verification, pending

One isolated Windows MSVC `wang-host` lib test group:
- Two healthy owned requests use the same stable symbol through an
  actual in-Wang nested clock barrier. The new request completes
  first on a rechecked import order and renamed declaration; old remains
  pinned, finishes with its old result, then relinquishes its graph.
- Check-only unsupported state, namespace/clock effects, bad signature
  or scalar width cannot publish; normal old work remains callable.
- Equal bytes from a foreign or stale offer carry no authority.
  Abandoning the final unused old lease also retires it; narrowing
  clock policy cannot be reversed inside this publisher.

```pwsh
cargo test --locked --offline -j2 -p wang-host --lib verified_requests::tests:: --message-format=json-render-diagnostics -- --test-threads=1
openspec validate pin-verified-host-requests --strict
openspec validate hot-reload-modules --type spec --strict
```
