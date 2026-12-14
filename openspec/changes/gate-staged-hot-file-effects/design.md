## Context

The VM stages candidate globals and the candidate module policy, not the process file registry, its lazily initialized root, stream positions or worker-shared grants. Restoring a global copy could overwrite unrelated work.

## Decisions

- Extend the existing publication-effect gate. Only actual `HotInitialization` (preserving a previously installed program) checks the resolved builtin. Arguments run in their original order first. Package wrappers and aliases reach the same dispatch point.
- Reject `Sys.Fs*` and `Sys.Os*` even for superficially read-only operations: native dispatch enters a shared, lazily initialized registry. Include `Sys.Exec` and the direct byte-stream paths. Raw `Fs` is closed except for five observations which do not retain handles or change VM state. Do not broaden any authorization.
- Return a runtime diagnostic at the actual operation, not a recoverable JSON envelope that user code could ignore. Reuse existing failed-install restoration and successful-publication notices.

## Risks and migration

Move affected setup to a committed function. Reading a path is not a filesystem snapshot: access times and concurrent changes are outside this guarantee. Standard text I/O, networking, synchronization, dynamic libraries, raw pointers and arbitrary host effects are not covered. Rolling back this patch restores the earlier behavior without changing package bytes.
