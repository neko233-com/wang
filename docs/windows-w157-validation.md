# W157: encrypted archive bytes, readonly async views, and focused manifests

Scoped Foshan Windows x64 checks only. No full regression, formal platform sign-off, or deployment changes.

- Optional publisher-archive encryption seals exact signed ordinary archive bytes using system entropy. Small in-memory cases checked recipient and audience authentication, wrong keys, tampering, framing, and entropy failure. This does not yet certify encrypted first-package or hot-update integration, durable rollback, or protection of client secrets. Plain and signed-only paths are separate.
- The checker follows one exact immutable Any alias used in a known readonly carrier. It refuses a proved raw MemView on the targeted async path while still admitting the synchronous raw view, copied bytes, and scalar controls.
- The Windows compile-plan helper checks a pinned manifest, fixed allowlisted roles and source evidence. Its PowerShell fixture used synthetic Git evidence; the existing runner is not replaced by this helper.

Four Rust tests passed across two concurrent Windows Jobs. The separate PowerShell fixture also passed. All test roots exited naturally with both streams closed and no active processes; owned scratch was removed. There were no large or sparse files.