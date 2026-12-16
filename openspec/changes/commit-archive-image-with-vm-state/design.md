## Decision

Pass the optional exact image digest from the checked observation into the existing staged VM load. Assign it once at successful commit, before retiring the inactive VM owners and replaying buffered output. Keep digest assignment after fallible preflight and initializer evaluation, so those failures cannot change it. Plain loads commit no archive stamp. Initial CLI, ordinary, and owned archive loads keep their respective policies and phases.

The digest identifies the actual bytes decoded, not a path, timestamp, pending mailbox offer, or watcher observation. A second offer for the installed digest is consumed without restarting. Host callbacks are post-commit effects: an interruption does not roll back the already committed generation or imply that remaining callbacks will run. This does not catch panics inside the product or promise that a running host entry survives an unwind.

## Witness

On Windows, a checked ABI2 replacement prints and then fails a later initializer, preserving the old generation, capability ceiling, and exact digest. A valid replacement narrows the policy and commits migrated state; an intentional Rust host panic interrupts only the post-commit print at the real restartable reload boundary. The witness catches it outside that boundary and proves a fresh reoffer of the same bytes does not repeat initialization.
