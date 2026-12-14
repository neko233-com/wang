## Check once, admit once

The argument must have an independently checked signed int32 type. Unsigned, wider, erased and unresolved values cannot be implicitly coerced; typed integer literals, already-proven constant computations and explicit supported conversions keep their usual semantics. Known out-of-range int32 constants fail E_TASK_DEADLINE_RANGE. Computed values are evaluated once before either backend validates them.

A runtime value outside 0..60000 publishes a real failed Task directly through the normal registry/scope terminal protocol. It does not enqueue a deadline, acquire a pending timer ticket, start a monitor, write a diagnostic or take any generic trap path. Parent outcome aggregation remains normal Task semantics; the parent's own reason is not overwritten by a child's failure. Owning the duration computation does not imply rolling back any earlier user side effects.

## Stable typed observation

Task.DeadlineFailureCode accepts one checked Task and returns int32: 0 for no own deadline failure, 1 for range, 2 for capacity, and 3 for service unavailable. Codes are frozen with terminal publication and read-only. The VM retains a typed DeadlineFailure, and the native private runtime initializes its matching field for all Tasks. Timer startup/queue/wait infrastructure can report reason 3 where a Task record exists. If no record can be allocated at all, do not manufacture a handle. Other Task and frame ABIs remain unchanged. The read-only query is admissible in a checked closed task; creating a new deadline inside such a closure is not.

## Boundaries

The original Window x64 MSVC VM and in-tree PE policy remains in force, including when querying a deadline reason. No hosted/plugin/hot/Wasm/other-platform fallback. Existing timer ordering, inherited cancellation and idle/drain tickets stay unchanged.
