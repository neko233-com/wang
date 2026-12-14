## Context

The terminal gate, ready tickets and one-shot delivery already exist. The checked call's qualified declaration and original operands are authoritative. A project-local expression ID or nominal key is never a persisted identity or an external ABI.

## Goals / Non-Goals

- Establish a single producer and consumer proof on existing scoped scheduling. Reject ambiguous ownership, unsupported return shapes and status-only substitutes at check time.
- No generalized task generics, arbitrary captures, multiple produced children, payload persistence, hot continuation replacement, mobile or WebAssembly implementation. No extra public Wang API.

## Decisions

1. **One compiler capability.** `ir::TYPED_ASYNC_ENABLED` is compiled from an absent or exactly `1` value of `WANG_P01_TYPED_ASYNC`. An invalid value is a compile error. Unset and enabled compilers must not reinterpret each other's archives. No program can change mode at runtime.
2. **Two direct start sites.** A private, plain synchronous entry binds a unit consumer. The private consumer binds exactly one same-module int32 producer and immediately awaits the immutable handle. Each site has a resolved `AsyncStart` target and `AsyncOutput`; the untyped Task carrier is not the proof. The child is never available to a callback, alias, field, container, second wait or synchronous method. The existing status handle of the unit consumer can still be observed by main.
3. **No replay.** A producer accepts one int32 and returns one int32 expression from its input, literals and checked integer arithmetic. A consumer accepts int32 and optionally Channel<int32>. The continuation proves its first instruction is a launch, verifies its producer and argument IDs, then resumes at the next instruction (PC 1, Stop, no spill or backedge). A sole bit 39 in the private target descriptor denotes this produced child; bit 38 remains the distinct local timer form. Both existing executors must verify that no synchronous or direct host invocation of a typed worker is substituted.
4. **Nominal terminal encoding.** `await.child.int32` only binds to the checked child operand. The unspellable internal key `@TaskOutcome<int32>` and existing named-payload codec distinguish Ready(int32), Cancelled() and Failed(). An identical-looking user enum does not confer this identity. Only the Ready arm binds a payload. No Pending, sentinel or status conversion. The projection must be matched exactly with three unguarded cases; the selected scalar can be observed with Io.Println or a captured channel's TrySend.
5. **Terminal ownership.** The producer may stage an int32 but cannot publish it before frame cleanup and descendant drain. Failure wins over cancellation. A cancelled waiting parent does not run its suffix. A live waiting parent receives the child's terminal disposition once; observing Failed does not clear the parent's aggregate failure. Missing payloads, cycle/protocol faults or stale deliveries must not become Ready. Existing queue capacity and worker budgets remain in force.

## Risks / Trade-offs

The narrow proof intentionally rejects many useful async programs. In particular an async helper cannot be switched implicitly to synchronous behavior. The explicit unit experiment stays on its existing proof until all retained fixtures can migrate. The two typed frame shapes are separately closed over a small instruction set; any additional helper, owned temporary or control path needs a real failure/cleanup proof, not a larger unchecked allow-list. Archive checks, assembly/runtime changes, throughput and worker behavior require independent evidence.
