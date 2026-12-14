## Input ownership

`Project::discover` and watched discovery share root selection and parsing. Only the latter receives a temporary observer. For an existing selected manifest, the same buffer feeds both SHA-256 and UTF-8/TOML decoding. This includes malformed bytes. A confirmed synthetic root records absence, not an empty file. A directory, unreadable file or failed metadata lookup is not absence and provides no authoritative byte sample.

A directory uses the selected package entry. A file still searches for its nearest manifest and overwrites the entry with the invoked filename. The observation predates this transformation. Only the chosen root may supply evidence; the search is not a subscription to all ancestor directories. Keep the canonical directory key joined with `wang.toml` as registered by the loader, not a manifest symlink's resolved destination.

## Acceptance and retry

The watched path runs the same named-profile check before invoking the existing loader and checker. A matching successful root observation is attached to that attempt's configuration, including checked hits. Setup or checked errors preserve the previous checked program. If the failing read matches the prior root, update that existing snapshot key even when the loader never recorded source paths. No new keys are granted by this receipt. The actual checked graph, effective permissions, and lock inputs still decide reuse; a manifest hash alone never decides it.

The CLI emits setup messages and diagnostic vectors as before. VM candidate staging and runtime permission preflight remain separate and unchanged. These tests hold prior builds and compare their behavior; they do not claim observation of a live restart or plugin state.

## Boundaries

A caller-supplied `Project` can be synthetic or transformed, so `build_project` cannot attest to original root bytes. Use the path-based session for filesystem discovery. Empty read failures, changes to previously untracked ancestor choices and general filesystem snapshot isolation are not new guarantees.
