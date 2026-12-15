## Observation

Keep the existing fingerprint pass, rewind and actual byte read. The existing envelope parser must accept the bytes used for validation. EOF alone is not evidence of a complete envelope. If later validation rejects, the watcher has the digest of those exact bytes; it never rereads the path to infer a newer rejected image. Incomplete envelopes and read failures still use their old diagnostic and deduplication behavior. A structurally valid observation cannot guarantee a coherent producer transaction; writers should replace a completely staged file atomically.

## Ownership

The watcher and the restartable VM use the same mailbox lock. On a qualifying refusal the watcher takes only an unconsumed archive offer with a different digest and releases it outside the lock before reporting the diagnostic. A VM that already took a candidate is unaffected. There is no operation on the installed image, hot state, or pending source offers. A later checked image and restoration of the installed bytes use existing VM safe points.

The CLI-only adapter exposes neither raw image identity nor new authority. Native-plugin adapters and normal decoder APIs retain their original return and diagnostic behavior. The opt-in queue counter describes a completed mailbox offer; it is not a commit receipt.
