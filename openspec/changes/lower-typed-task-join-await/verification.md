# Verification

- `wang test tests/typed-task-await.test.wang --strict` and `--native --strict`: both fixtures pass on VM and self-linked Win64. Instance Join and Await plus static Task.Join evaluate a counted operand once each; collection and user-defined Join preserve their own results.
- Foundation query resolves exactly three nominal Task waits as `await.task.join.sync`, with Bool result. The collection/class waits remain `await.sync`. Eight foundation Rust tests and five fallible-task CLI tests passed.
- The three task-join cancellation cases pass on both backends. The existing `examples/async.wang` produced the unchanged two output lines on VM and fresh strict native.
- wasm32 compile check and strict OpenSpec 162/162 passed. No scheduler, runtime objects, ownership transfer, or actual suspension changed.
