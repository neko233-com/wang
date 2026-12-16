# Private Win64 authored typed-deadline fixture object

This is source-only test infrastructure, not the shipping FS asset or a
language admission change. Build and run it only through separate explicit
qualification. The original C-only custody witness is a different object and
cannot stand in for generated authored proof.

## Private fixture roles

* Compile only `crates/wang-aot/tests/fixtures/private_typed_deadline_authored_runtime.c`
  for this runtime role. It includes the real FS runtime, defines no `main`,
  and must not be linked together with the normal FS object. Keep the matching
  freshly measured x64 stack object separate.
* Fixture runtime provides strong private
  `wang_private_deadline_fixture_{mainCRTStartup,enter,submit,observe,fail}`.
  Select that startup explicitly, not the ordinary or pure-leaf startup.
  `enter()` returns a `u64` 0 or 1; `submit(i32)` returns 0 or the private
  `u64` ticket.
  `observe(u64)` returns the existing private high-32 status / low-32 result
  packet. The low 32 bits carry a result only on Completed and may legitimately
  be zero. `fail()` takes no status from the generated image;
  it selects the diagnostic from the runtime's own observed phase and debt.
* Only the checked authored COFF supplies strong `main`,
  `wang_private_deadline_fixture_pc0(i32)->u64` and
  `wang_private_deadline_fixture_pc1(i32)->i32`. PC0 produces
  `u64(u32(capture)) + 1`; the runtime validates that exact action before its
  real timer submission. PC1 is called only with a completed owned timer
  delivery and returns the same checked signed capture. There is no authored
  Bool Join, result-status argument, shell, fallback VM or legacy callback.
* Measure freshly produced runtime/stack/authored COFF, verify exact strong
  definition/references with disjoint roles, and fail before output for a
  stock/probe/hosted/stale role. Ordinary macro-off assets contain none of
  these symbols. No public AOT route is bound to this fixture.

Real worker TLS owns each frame turn. The timer queue owns the dormant frame
between turns. PC callbacks run outside the graph lock and the wrapper then
reauthenticates exact worker birth/frame/TLS before staging. Root observation
waits for the original worker and timer handle receipts before publishing
any typed result. A held lease or exhausted drain is a non-success, not a
synthetic signal/close or successful drain. The root's completion wait allows
the admitted 60-second deadline range plus grace. Existing exact reapers may
spend their own bounded Win32 wait; workers never sleep awaiting the deadline.

When a later emitter exists, run separate owned PE cases on authored source:
`n=7` prints exactly `7\n` and exits 0; `n=-1` produces no stdout or PC1 effect
and exits 1 with `E_TYPED_TASK_FAILED\n`. Observe that range rejection used the
real private child, not an emitter-side guard or a manufactured packet. Both
require image/relocation proof and an actual owned-process receipt. Keep the
already-qualified deterministic W137 C cancellation witness separate. These
authored cases have not been built or run by this source change.
