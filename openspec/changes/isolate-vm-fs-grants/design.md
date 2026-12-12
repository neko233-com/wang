## Context
The old static SysState contains root, handles, advisory locks and four grant flags. All test threads share it and the delete token races in native-log.test.wang.
## Goals / Non-Goals
Independent grants per VM, same defaults on new VM, retain grants on reload and across its own task dispatch. Not a sandbox for untrusted code. Process-wide I/O resources, root and file lock semantics, Wasm and native executables are outside this change.
## Decisions
Root Vm owns a shared capability record. Pass it through Scheduler to workers before loading their program. Restrict the new state to native interpreter builds. Keep public builtin dispatch signatures and error handling unchanged.
## Risks / Trade-offs
Do not accidentally inherit permissions via thread-local storage. Do not hold an additional lock across host operations; mutate all four flags atomically. Verify repeated parallel runs and explicit VM isolation with synchronized operations.
