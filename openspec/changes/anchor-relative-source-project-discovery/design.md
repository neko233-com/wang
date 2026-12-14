## Context

A path such as `src/nested/main.wang` has a finite list of relative ancestors. Its empty parent is not a usable root, while a bare filename in a nested folder has no lexical reference to the package above it.

## Decisions

Resolve the direct file's search start to an absolute path and walk its ancestors, preserving the existing nearest-manifest and failure rules. Do not resolve a file symlink to a different package. Keep diagnostics for manifests under the working directory relative when the input is relative. The native fingerprint remains origin-bound: equivalent spellings of the same checkout match, but unrelated checkouts are not made interchangeable.

## Verification boundary

A dedicated integration-test process serializes directory changes with an RAII guard, restores its previous directory on normal exit or unwind and removes only its own files. No child processes, remote dependencies or generated applications are needed.
