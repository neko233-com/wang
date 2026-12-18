## Scope

From the [migration census](../../../docs/ordinary-async-migration-proposal.md),
these five files have no resumable entry and no dependency on the provisional
await opcodes. Replace seven declarations and six prefix waits:

| Source | What must not change |
|---|---|
| `examples/hotpatch/src/Main.wang` | The room import, scalar hot state, output and archive entry. |
| `tests/l01-keyword-contract.wang` | The contextual names, direct nested arithmetic, coroutine launches and their delivery order. |
| `tests/typed-operators.test.wang` | Both additions, signed width, unsigned output, short-circuit and operand order. |
| `tests/task-join-boundary.test.wang` | Instance Join, static Task.Join and instance Await with pending and terminal targets; a live waiter still receives false for a cancelled target. |
| `crates/wang-cli/tests/support/task_join_boundary.wang` | Self-cancellation occurs before joining. Neither the new last argument, the callee nor the next statement may print; the retained Arc must be released. |

## Boundaries

Removing an expression prefix does **not** remove the blocking operation.
`Task.Launch` still owns the worker. The two unconverted synchronous fixtures are
deliberate: `tests/typed-task-await.test.wang` supplies the nominal/non-Task IR
projection assertions in `foundation.rs`; `examples/async.wang` still supplies
the syntax smoke marker. Migrate each together with its replacement contract at
the language switch. All 29 resumable fixtures remain untouched. No completion
of ordinary typed async, hot continuation migration or new ABI is implied.
