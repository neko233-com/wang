## Decision

Seed the observer from the immutable byte image decoded at startup. Hash each poll in fixed-size chunks without retaining the last image. On a changed sample, collect the candidate bytes, derive their own digest, and decode those same bytes. A sampling race cannot acknowledge an unchecked image or enqueue the already observed image. The digest is observation identity, never an admission or authenticity proof.

The observer remembers the last complete image it attempted, not the last VM generation. An identical sample or temporary missing file queues nothing. After normal read or decode failures, a new valid image still reaches the same VM transaction. Pending work can still be superseded according to the existing slot; the waiter gets no new commit acknowledgement.

## Boundaries

Shorter/missing windows between polls can still be missed. Publish via same-directory atomic replacement; don't depend on observing every in-place write or intermediate version. Idle polls read the file but neither allocate a full image nor type-check. Native `WANG_PLUGIN` retains its existing metadata-triggered observer.
