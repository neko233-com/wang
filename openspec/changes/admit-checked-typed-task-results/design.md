## Checked shape

The existing generic type syntax supplies the explicit destination of `Task.Launch`. The first supported type is exactly `Task<int32>`. In a global-free program with a direct, ordinary `main`, admit one immutable lexical binding `let pending: Task<int32> = Task.Launch(worker, input);` and one subsequent immutable binding `let result: int32 = await pending;` in the same main body. The result annotation can be inferred; the launch type cannot. The worker must be one directly named, unshadowed, non-generic async Wang function with one immutable `int32` parameter and declared `int32` return. Its checked body returns that parameter, optionally after the exact checked `Assert(false)` failure operation. No other worker body or producer is covered.

The checker records the qualified function identity, typed capture and exact resolved launch/await expression IDs. The VM rebinds those records to the actual executable main and the same lexical local. The typed local does not escape through ordinary expression evaluation, legacy Join, delimited scopes, callbacks, dynamic type conversion, assignment, return, host interfaces or ABI representations. Project module policy still applies to the Task namespace.

## Executor admission

Only the sealed one-shot source CLI entry on Windows x64 MSVC can admit this checked pair. It binds the exact checked project to a fresh owner before load or source effects. If eligibility, identity or authority fails, the VM refuses; it does not fall back to the contained legacy executor. In this scope ordinary producers and other Task operations are not admitted alongside the typed pair. A checked Arc, reopened library and ordinary Build do not create the grant.

The source root evaluates one scalar capture once, enqueues one actual owned worker, and waits on a private exact observer outside the worker. The result is checked at the fixed-width boundary. Failure, cancellation, admission refusal and timeout do not produce an integer. The observation has a two-second work bound; failed roots separately use the existing bounded owner drain. Worker scope and scheduler retirement remain distinct from result publication.

## Not included

The ordinary checker still rejects this source for ABI 2 encode/decode, native/AOT, embed, watch/hot and other hosts. Reconstructed ABI 2 source does not carry a source executor grant. Native does not repurpose its Boolean task ABI. This contract does not admit general typed results, arbitrary async workers, typed worker-side await, mixed producers, cross-platform execution, or claim long-run stability.
