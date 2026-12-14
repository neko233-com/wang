## Context

The loader already returns a digest of validated lock bytes or an explicit absence. A failed read is not absence. An unseen package has no input record. A check hit may reuse the same program only if locks also match.

## Decisions

Key consumed lock observations by the actual lock path. A successful snapshot can use the session's last proof only for its matching live checked program; leave the standalone snapshot constructor available for builds without session evidence. Give a checker rejection its own observations instead of the previous generation's. For loader errors keep the existing scoped failed-input policy, never constructing a success record from the error. Register a dependency lock with the canonical root already used to load it. Preserve the previous manifest observation and exact source bytes independently.

## Limits

This does not make the filesystem transactional, broaden recovery for failed external package loads or claim every manifest byte is snapshotted. The offline cache fixture uses an already-present local package and no revision pin; no network, Git command or background watcher is required.
