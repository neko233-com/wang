# Windows x64 MSVC evidence for checked ordinary leaf recovery

Scope: based on the official `e028ccb3d2d1f26523453f0c3330c6cc037c5d62`
production tree and the staged design-only successor `444051d`, on NEKO233.
The [prior audit](../plan-checked-task-terminal-failure/verification.md) captured
the divergent legacy result before this implementation.

```powershell
cargo test -p wang-aot --lib checked_ordinary_leaf_ir_releases_exact_initialized_owner_before_return --offline
cargo test -p wang-cli --test resumable_task_parity windows_checked_ordinary_leaf_ --offline
wang format crates/wang-cli/tests/support/checked_ordinary_task_leaf.wang --check
openspec validate recover-checked-ordinary-task-leaves --type change --strict --no-interactive
```

The positive source fixture uses `wang run` and a fresh `wang build
--no-plugins` with no compiler override. The MSVC executable's manifest names
`bin-aot` and has `retention.pe_runtime`; there is no VM fallback. Both
executions exit zero and emit these exact stdout lines:

```text
parent saw unlinked failure
caller saw assertion failure
ordinary leaf returned
ordinary leaves checked
```

The exact stderr is `wang: task panic: ordinary leaf panic\nwang: task panic:
assertion failed\n`. Neither failed worker reaches its later statements. The
scoped parent joins the Failed ordinary child, confirms late cancellation is
refused, and itself completes normally. The passing ordinary leaf returns with
Completed and is not marked Failed.

The Cranelift test checks the actual failure successor from a recorded assertion:
the release block contains one ownership drop of the first initialized Arc,
not the later binding, and returns through the existing task thunk. The native
runtime publishes only after that thunk returns. In a separate physical
comparison, two equivalent fresh PEs have the same failure and join effects;
adding one Arc before the failure increases the real allocator counts by
exactly one allocation and one free. The later initializer is never executed.
Freestanding fresh/reused blocks charge bytes differently, so no equality of
byte totals, registry reclamation, or invocation release is inferred.

The same checked function called directly still propagates an ordinary source VM
error and exits the standalone PE ordinarily. A function alias remains
ordinary in VM and retains the existing unsupported native alias diagnostic.
A local Win64 hosted compiler override rejects the checked mode before invoking
an external compiler. No hosted or non-Windows run was made. Outside this proved
body scope, admission and worker setup failures, allocator failure, native
exceptions, cancellation races and lifetime/reclamation policies are unchanged.
