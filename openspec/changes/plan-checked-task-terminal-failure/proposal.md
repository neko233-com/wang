# Plan a common checked failure exit for handled tasks

Windows source VM and the default self-linked executable do not give an ordinary
task's body error the same caller-visible result. The VM can report a completed
task despite logging the body error; the standalone PE can terminate before the
caller sees any task result. The existing checked `Task.LaunchFallible` path
agrees across both backends for explicit Wang panic and assertion failures.

This documentation change records that gap, not a permanent backend distinction.
The next implementation should reuse checked cleanup and publish the same
terminal result only after the cleanup is proved. It must keep scope linkage,
cancellation and recovery separate. Nothing in this change edits runtime behavior,
broadens the existing opt-in or makes arbitrary faults recoverable.
