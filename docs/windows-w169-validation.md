# W169: .NET host retains values across Win64 hot reload

On Foshan, the current archive CLI built four tiny authored ABI2 fixtures; their compiled archives totaled 2,261 bytes. The exact checked-in managed program and wrapper were compiled offline with preverified Roslyn and run once on the pinned .NET host against the matching current x64 Embed DLL. The Windows SDK smoke's normal dotnet build orchestration was not exercised because the standalone SDK was not installed on this machine.

The host serializes all operations on one owner thread. It retains a nested v1 value after releasing the parent; an invalid candidate initializer leaves v1 at 11, the retained value at 117 and host callbacks at zero. A successful v2 replacement preserves the hot counter and exposes an independent value 229 alongside the old 117. An explicit release makes the old token stale while v2 remains usable. The existing schema rejection, committed callback and cold reset checks also passed.

This is a real managed/native SDK value-ownership check. It does not cover concurrent C ABI calls, unloading old native code, whole-application restart, encrypted publisher transport, or durable activation. No full regression, standalone AOT build/run or hosted CI was used.

All bounded test processes exited naturally with both streams closed and no descendants. The measured test scratch was cleaned: 14 exact files and eight empty directories, 171,044 bytes of files. Compact validation receipts remain; the shared build cache is not test scratch.
