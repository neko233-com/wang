## Failure observation

Only an actual NotFound on a selected single-component relative `.wang` import from an already opened root-package source can add a missing-file probe. Use the canonical containing directory of the importing file. Probe regular-file presence by metadata, without reading bytes or following a leaf link, and require the parent still resolve to the same canonical directory. The resolver's failure is the initial missing state, not a later sample. Package/Git paths, unresolved parents, target wildcard or nested path discovery, unavailable entry files, and inferred names from diagnostic output are not added.

## Retry and accounting

Use attempted input observations from the original load/check; remove the second resolution and parse pass on failure. Keep last successful checked content paths and only the latest failure's eligible observations. For newly read source files, capture the exact bytes consumed even when syntax checking fails. A successful graph replaces the watch set, removing stale edges. Every retry uses normal manifest, lock, import, semantic and live-policy checks. A partial graph is never published.
