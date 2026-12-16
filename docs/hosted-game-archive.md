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
