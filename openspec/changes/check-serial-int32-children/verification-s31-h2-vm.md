# S3.1 + H2: one private VM root-retirement witness

Foshan, Windows x64 MSVC. The measured detached commit was
`4e423372045141dbc68e2cf1050e20b3c10ed608` (probe), directly over
`956976f683da551b1ca1431ef6c65264d8861a1e` (joint Rust implementation)
and `b80c482146ecef52b1b4db9325beb9c403f4e123` (S3.1). This is not a
production cutover or validation of native/CLI/archive parity.

## One targeted run

Compiled in an empty private target with only `WANG_P01_TYPED_ASYNC=1`
among Wang options, dev/test debug 0. The binary's dep-info records
`WANG_VM_ROOT_QUIESCENCE` **unset**. Only the test installs a per-VM
`Some(Duration::ZERO)` cleanup budget; it does not turn on the general
trial. No other Cargo root was active at launch. A receipt-script parse
error before directory creation launched nothing. One Cargo run followed:

```text
cargo test --locked --offline -j 2 -p wang-core --lib -- --ignored --exact scheduler::resume_tests::typed_graph::owned::s31_private_root_serial_retirement --test-threads=1
```

Result: **1 passed, 0 failed, 0 ignored, 198 filtered out**, 0.01 s test
time. Three existing reflection dead-code warnings. No other tests ran.

## What the assertions cover

- The original `typed_async_serial_argument.wang.txt` runs normally:
  `28\n46\n`, three terminal tasks, no pending work or resumable slots.
- The failure is a controlled **synchronous root** `Panic("stop after first")`
  in a modified driver, not a child panic, fabricated result or producer
  fault. The same workers run. A single-worker FIFO holds the real frame
  after PC1 consumes the first child's `ReadyI32(28)` and evaluates the
  second operand, before publishing a second child. The parent ticket and
  owner match, and the stale first-epoch notification does not retire it.
  The root error stays first, followed by a cleanup timeout. Reuse is
  refused while held. After release, the owner is quiet, the parent is
  cancelled and the first child completed, with no waiters, exactly two
  terminal records, zero pending/resumable counts and the extra pin gone.
  Only 28 is readable; the same VM can call `alive()` and obtain 42.
- An independent Unit-await program begins with an ordinary launch.
  Owned preflight reports `E_VM_ROOT_ROLE` with zero registry rows. The
  same loaded program runs normally with the local budget removed.

## Boundaries before wider integration

This path admits checked direct int32-child consumers at one or two sites
only under the existing site/worker proof and host-root context (depth 1,
not a worker, current task or HTTP request). This run exercised the **two**
site case only. Graph preflight conservatively scans checked project roles,
not just dynamically executed paths. Unit-await, scope/select/scheduled,
drain/failure/ancestor, typed timer observers, local deadlines and HTTP
child consumers remain excluded under this owner; only Unit rejection was
exercised here. Handoffs for those roles need independent admission,
notification and retirement evidence. No rollback of earlier independent
cold initialization, wider host coverage, native cutover, ABI change or
default enablement follows from this result.

## Receipt

Private evidence directory `h2-s31-joint-4e42337`. FIFO barriers and
retirement waits capped at 10 s; pre-enrolled Windows Job deadline 119 s.
Cargo PID 103444 started 2026-12-14T23:20:05.6602101Z, exited 0 and was
waited. One unidentified member was still active at root exit and after
8 s. Only this Job was stopped; final active count 0, Job closed and root
PID absent. This was **not** a naturally empty outer Job. VM lifecycle
assertions are independent of the process cleanup.

SHA-256 of retained files:

```text
66C3924849459D58908992E0F78DFAD7C599C65E2CE20B4FDECD75DCE7DF4DF0  wang_core-553cfae25d4bf64d.exe
C376346F8AD7BA60121B9486C30F2DDA1226C58CF56909A4BB13C7C2D55CF42F  wang_core-553cfae25d4bf64d.d
E7B6B7E0E263959CD5FF36E975D882BFA30F6C5CF0F246A542DE2990782787D4  s31-exact.out
C69D6FA47CD6016F281557C3BFC0CC8E137CDFF4B7E38EC1670D4A5DE7434D26  s31-exact.err
A3D60D64EEB8A7013258353DD144EE40FD4B790009CA8C08684A480D3576D44E  s31-exact.exit
018866A643E7D03411C54A41E8F440F1B8F14DA33E63F6A418C8FA575155E09D  s31-exact.cleanup
422AB44D086FE70FC9A3758679BA9ACAB5D9EC59FE5158F90A799FB5248A583C  jobs.txt
```
