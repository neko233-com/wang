## Why

An installed Git subdirectory depends on an exact existing checkout. The
legacy cache initializer expects a repository-root package and cannot provision
a rootless monorepo from an empty cache.

## Change

Add an explicit first-use operation for one named Git source at a supplied
full commit. Validate member declarations/contents before adopting the
snapshot and committing the application lock. Keep regular source commands
offline, with no default HEAD, existing pin advancement, or root fallback.
