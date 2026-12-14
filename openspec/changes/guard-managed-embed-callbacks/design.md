## Context

The wrapper holds strong references for reverse P/Invoke. Native registry replacement (`wang-embed/src/host.rs`) is synchronous and name-based. The host calls the selected function on the same stack and consumes its result before returning. Diagnostic dispatch (`engine.rs`) copies a pointer only for the current report. Neither callback is copied into a loaded project. In `wang-core/src/scheduler.rs` ordinary and resumed native workers create their own `StdHost`; neither job carries the embedding registry.

## Decisions

- Use the existing v1 getter before initialization. This is not a layout fingerprint or validation of an untrusted library.
- For one non-reentrant owner thread, a successful registration return is the handoff point. Strict UTF-8 makes ordinal managed name equality agree with native bytes. Reserve a new slot before P/Invoke; success assigns a reference without growing the dictionary. Failure removes only an empty reservation. Hold both delegates through the call.
- Keep the instance alive through callback-capable native calls. Update the diagnostic root after native return, retain all current roots through shutdown, then clear them. No independent thread may call, dispose, or rebind through a raw handle.

## Limits

The proof depends on synchronous invocation and the stated exclusive owner. A future asynchronous callback registry would need explicit quiescence before retirement. The test concerns managed reachability, not RSS, a new threading guarantee, dynamic library unload or Unity/IL2CPP certification.
