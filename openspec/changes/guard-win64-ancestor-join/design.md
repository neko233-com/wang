## Context

A parent receives its own handle via an exclusive channel, passes it alongside an already joined Task, then sends the new observer to its driver. Parent completion waits for the observer. Its explicit parent Join must therefore refuse immediately.

## Decisions

- Preserve exact checked driver, launch, worker, self transfer, observer start and delivery, await, Join and answer identities. A private role map 0x2119 reserves [ready, selves, children, answer] and requires three distinct fresh capacity-one channels. Only the launching root sends this scope once; only that callback receives it.
- Accept the child under live parent TLS only after the exact self receive. Its one-site [ready, own, answer] mask selects slot zero. A separate phase prevents the physically similar nested-drain callback from lending any launch authority. Explicit synchronous Join still uses the existing runtime refusal, never a substituted constant.
- For initial and subsequent registrations, check ancestry of the selected target under the heap gate. A cancelled waiter retains cancellation precedence. A noncancelled Unit cycle cannot join a queue or run a body; after unlocking, release once and publish a failed waiter, not a fabricated target outcome. Existing status-only Join behavior is unchanged.
- Abort only a certified handoff and never cancel an external dependency. An empty answer after both joins is an error, not a blocking wait. Revert the opt-in lowering and runtime together.

## Non-goals

No general cycle-as-value semantics, arbitrary parent callbacks, detached ancestry, public descriptor, archive changes, or default switch.
