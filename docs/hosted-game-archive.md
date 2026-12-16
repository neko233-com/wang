# Windows Rust host: plain game archive ticks

The Win64 MSVC Wang host HostedArchiveSession lets a native Rust game loop
open an ordinary, caller-trusted .wanglib from bytes and invoke a chosen
public synchronous zero-argument int32 entry once per step. It does not need
a Wang main function, spin a watcher, or restart the application's loop.

Between steps, pass the exact new bytes to apply. Committed means the VM
installed the checked program, compatible hot state and its baked capability
ceiling together. Unchanged means the exact image is already installed.
An ordinary error leaves the existing VM generation usable; the caller can
continue stepping it or submit corrected bytes. The entry is checked before
candidate initialization. A Rust unwind is not a rejection receipt; if the
caller catches one during a VM operation, this session is no longer usable.

This is the ordinary, unsigned NativePlugin route. The caller establishes
trust in the bytes. It makes no claims about download or durable replacement,
version pinning, protected archives, preempting tasks, unloading native DLLs,
or support on other platforms.

## Optional C SDK on Win64 MSVC

The optional [C ABI 1 session header](../examples/host/wang_host_session.h)
wraps this same Rust owner with StdHost. The independent session-version
symbol and four functions do not change the original path-based ABI or
mobile wrapper. Dynamic consumers must resolve the new symbols separately.

A token is a nonreused number within one loaded host-library instance, not
a pointer. Use and explicitly drop it on its creating thread; tokens cannot
survive unloading or be reused with another DLL instance. The SDK does not
create a watcher or management thread;
ordinary Wang execution keeps its existing semantics. A same-token reentrant
call returns BUSY; a stale or other-thread token cannot open or free a VM.
The SDK caps slots per owner thread and input size per span, not total
sessions or VM memory across the process. It copies input before VM
admission and retains no foreign input pointer. No runtime objects or
callback interfaces cross this ABI. Result codes distinguish commits, exact
no-ops, Wang rejection and step errors; failed create/tick never write their
output. On unwind-enabled builds, a caught Rust panic inside a live
operation poisons the handle, not a rollback receipt. Caught payloads are
dropped outside the registry; if their destructor itself panics, the process
aborts rather than leaking the payload or allowing an unwind through C.
The shipping Release profile uses panic=abort, so these catchable-unwind
results do not apply there. Ordinary process-exit operations, aborts and
unsafe third-party native code are outside this guarantee.

The C smoke source under wang-host/tests/fixtures is an authored future
Win64 consumer, not an executed result. The SDK adds no protection, download
or durable replacement policy, worker preemption, or DLL unload authority.
