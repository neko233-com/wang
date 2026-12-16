# W165: protected activation transaction model

A single focused Win64 Core test passed on Foshan. It used only an in-memory test store and small authenticated snapshots. The slot had to be explicitly enrolled or provisioned; missing state did not become a new install. The model stages the exact immutable object, attempts one conditional replacement, then observes and authenticates the active slot and its object instead of trusting a replacement result alone.

The test checked that an interruption reported before the slot operation leaves the previous release intact; an error reported after the replacement can still be verified as committed; and an unreadable or indeterminate result does not continue as if it were safe. It also rejects stale state and conflicts against an existing immutable object. The runner exited naturally with both streams closed and zero active processes and removed its empty scratch directory.

This verifies the private model, not an actual file-system transaction, VM activation, process restart, power loss, or durable rollback protection. No broad regression or hosted CI was used.