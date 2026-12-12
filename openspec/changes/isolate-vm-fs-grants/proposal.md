## Why
Concurrent Wang gates for BlackEngine's CLI intermittently fail because one VM revokes another VM's filesystem grants. A delete grant also becomes visible to unrelated instances in the same process.
## What Changes
Isolate the interpreter grant set per root VM; share it with that VM's scheduler workers only. Verify independent VMs and parallel tests.
## Capabilities
### Modified Capabilities
- `stdlib-fs`: interpreter capability lifetime.
## Impact
Interpreter, native host builtins and pool attachment. No change to CLI syntax, filesystem path checks, compiled players or disk layout.
