# Measured Windows body-error boundary

These are observations, not compatibility requirements. Executed on NEKO233 from
the Windows CLI built at `703ebb099632ea0f5f8ed624ab7d4a74cb0a9e05` plus only
the fixture repair `c9bf04a32a8fd7d8d8d1577c04b891d918ad1d73` (no production
delta in the repair). This documentation does not rerun or broaden that gate.

## Same ordinary source for both backends

Run this file in an isolated scratch directory. The measured other five cases
replace `Task.Launch` with `Task.LaunchScoped` or `Task.LaunchFallible`, and
replace `Panic("ordinary-audit-panic");` with `Assert(false);` for the assertion
variant. Each probe starts one named worker, has no captures and prints the
observer state only after Join.

```wang
fn worker() {
    Io.Println("worker-entered");
    Panic("ordinary-audit-panic");
    Io.Println("worker-after-body");
}

fn main() {
    let task = Task.Launch(worker);
    let joined = task.Join();
    Io.Println("join={joined};done={task.IsDone()};completed={task.IsCompleted()};failed={task.IsFailed()};cancelled={task.IsCancelled()}");
    Io.Println("main-after-join");
}
```

```powershell
Remove-Item Env:WANG_AOT_CC -ErrorAction SilentlyContinue
wang run entry.wang
wang build entry.wang -o pe --no-plugins
.\pe\entry.exe
```

The probes captured exit status and each stream independently with a 10-second
process timeout. The pack showed `target=bin-aot` and `retention.pe_runtime`
for every fresh standalone PE. No case printed `worker-after-body`.

| Worker launch | Source VM, both errors | Default Win64 PE, both errors |
| --- | --- | --- |
| `Task.Launch` | Exit 0; recorded Completed; caller continued | Exit 1; no observed terminal result or caller continuation |
| `Task.LaunchScoped` | Exit 0; recorded Completed; caller continued | Exit 1; no observed terminal result or caller continuation |
| `Task.LaunchFallible` | Exit 0; recorded Failed; caller continued | Exit 0; recorded Failed; caller continued |

For ordinary and scoped VM cases the exact stdout was:

```text
worker-entered
join=true;done=true;completed=true;failed=false;cancelled=false
main-after-join
```

The ordinary and scoped PEs printed only `worker-entered\n`. Both fallible
executors printed:

```text
worker-entered
join=false;done=true;completed=false;failed=true;cancelled=false
main-after-join
```

Each diagnostic was one line, terminated by LF. Substitute `ordinary-audit-panic`
for the panic case and `assertion failed` for the assertion case:

| Route | stderr line |
| --- | --- |
| Ordinary or scoped source VM | ``[wang] coroutine `worker` failed: runtime error: <message>`` |
| Ordinary or scoped default PE | `wang: <message>` |
| Opt-in source VM and default PE | `wang: task panic: <message>` |

## Contract and limits

R11 and R12 describe tree membership and cancellation. R13 and Checked Scoped
Assertion Exits reserve recoverable `Panic` and assertion guarantees for the
opted-in checked path; R14 specifies delivery of an already recorded failure.
The partial historical R4 prose about a worker panic does not establish
ordinary standalone recovery. Here Wang `Panic` is a language error, not a
Rust scheduler panic. The ordinary PE's exit cannot be recorded as observed
`IsFailed=true`. No hosted, other target, admission, scheduler panic or broad
recovery claim is made.
