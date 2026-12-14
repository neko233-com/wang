## Design

Classify a checked non-DLL `extern fn` at the one VM dispatch that invokes `Host::call_extern`. Reject it in the existing provisional hot initialization phase before crossing the host boundary. Reuse the previous task admission gate and preserve its error code. The caller can move the invocation into a named entry that the host calls after successful replacement, or into the new program's `main` after publication.

This is a dynamic guard, not whole-project static exclusion: a declaration, a checked but untaken branch, or an initializer skipped for a retained hot global does not invoke the host. A first load with no installed program, even with a preservation flag, is cold for these rules. DLL calls and other host operations remain outside the scope; we do not buffer or attempt to undo arbitrary I/O.

Owned files: VM dispatch and shared admission helper, standalone core regression, existing Windows .NET smoke fixtures, hot reload/embedding docs and their OpenSpec change.
