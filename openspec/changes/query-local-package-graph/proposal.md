## Why

Package tools cannot inspect checked dependency edges or the locks consumed by a local load without acquisition or building a native report.

## What Changes

Add one checked local package-graph query, using the existing local snapshot loader and project checker. Report distinct query-local package/module identities, direct edges and the exact parsed lock input hash. Keep the existing get, check, build and archive behavior unchanged.
