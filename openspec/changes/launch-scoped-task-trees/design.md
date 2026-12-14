## Scope and ownership

Launching from within a task with a handle registers the child against the caller's record before the worker can finish. In normal code or detached workers it starts a new root. The edge is an opt-in property of the launch; an ordinary launch into an existing tree is still unlinked.

## Completion and cancellation

Mark the body finished separately from terminal completion. The terminal transition occurs exactly once when the body has finished and the last child publishes its own terminal result. Propagate this transition iteratively, without scheduling a worker just to join children. Publish cancellation immutably with the terminal result. A request on an ancestor is visible at cooperative checkpoints but a child's cancelled result does not request cancellation of its siblings.

Refuse joins on self or a registered ancestor immediately with `false`; the call does not cancel either task. Arbitrary wait cycles, broader exception/failure cleanup and unrestricted async scheduling are not addressed. Native and VM support the same checked shape for the new API; backends retain their existing argument transfer limits.
