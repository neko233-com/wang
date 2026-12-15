## Observation and ownership

Keep the last checked offer's fingerprint metadata separately from the most recent attempt's poll baseline. Only two present, differing byte digests at the same tracked path can authorize withdrawal. An optional failed attempt contributes only its actual consumed source and configuration observations. The poll may still record unavailable inputs for ordinary retry decisions, but those observations do not affect the queued offer.

Withdrawal races with the existing VM mailbox take, using the same mutex. Whoever takes the offer first owns it; the watcher never interrupts or revokes an installation already owned by the VM. Remove the unconsumed pointer before reporting the later failure, then release it outside the mutex. No mailbox lock covers compilation, file access, diagnostics or program destruction. No archive watcher or ABI changes.
