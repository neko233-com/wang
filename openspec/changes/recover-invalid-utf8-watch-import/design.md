## Scope

Reuse the eligibility checks for a root-package relative sibling leaf. The resolver must already have opened the file by its canonical path. A missing leaf remains a metadata-only probe. A newly reached imported source whose bytes could not be decoded has no AST or SourceFile, so keep only its path and SHA-256 in the failed observation.

## Retry

Use the actual failed read, not a second open that can consume a newer save. Preserve pre-attempt fingerprints for previously watched paths. The usual snapshot comparison schedules a checked retry; unchanged invalid bytes do not spin. The previous checked graph stays live. Never use this mechanism to add a dependency package's failed imports or speculative directory probes.
