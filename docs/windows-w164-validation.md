# W164: coherent recovery-record validation and an erased-view check

Four focused Foshan Windows x64 tests passed across two concurrent jobs.

- The private fixed-size recovery record binds the expected enrolled authority to the exact authenticated archive, sequence and stored wire bytes. The in-memory cases distinguish explicit trusted first install from missing or corrupted enrolled information, accept the exact enrolled image as recovery rather than a new offer, reject a stale offer, and require a fresh higher sequence on an authorized reissue. Identical inner content does not substitute for different stored bytes. This layer does not write a file, publish a live App update, or prove real restart, crash durability or protection from whole-disk rollback.
- The checked async boundary follows one exact immutable Any return alias, including a bounded same-module forwarding control. The raw view is refused while the scoped synchronous, copied-byte and scalar controls remain accepted. This does not generalize erased lifetime proofs or claim native task execution.

The two jobs closed both streams and left no active process. Their exact empty scratch directories were removed. No physical large fixture, full regression or hosted CI was used.