## Why

A deadline created by a running activation has no Task capture slot. Treating it as an external timer loses ownership and risks evaluating the start twice. In addition, a failed activation Join alone cannot prove that the resumed worker actually sent its observation.

## What Changes

- Extend the isolated typed dialect with a private local deadline start and one nominal Unit delivery, reusing the checked deadline producer.
- Prove the exclusive signal queue, ordered direct starts, exact joins and matching observations from resolved expressions, not names or layout.
- Keep the original program untouched and add a mechanically checked typed companion and focused negative controls.

## Capabilities

### Modified Capabilities

- `async-await`: a checked local timer and a direct activation owner with ordered post-Join receipts.

## Impact

No new launcher, parser surface, general-purpose channel behavior, archive encoding, external-observer permission, scoped callback or release default. The companion with a scoped owner and an independent root timer is not part of this change.
