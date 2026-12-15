## Why

The checked ordinary VM wait optimization recognizes a narrow Bool continuation. The same nominal Task operand can already be written as a static join, a method join, or a method await, but the ordinary parking proof previously recognized only the method join.

## What changes

- Reuse the shared checked Task operand classifier for `Task.Join(task)` and nominal `task.Await()` in the existing ordinary VM wait proof.
- Preserve the existing function shape, implicit-scheduler admission, local Bool delivery, and cancel/close behavior.
- Separately stage the first fixed-width i32 result privately until successful terminal publication and child retirement. This is internal preparation only, with no scheduler producer, public typed Task, or native ABI change.

## Impact

No new language forms, watch or embedded admission, new OS operation, Win64 native fast path, or cross-platform acceptance. The tool test-plan changes are separate.
