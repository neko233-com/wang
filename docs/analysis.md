# `wang analysis`

`wang analysis` is the built-in online analysis surface for Wang programs. It
combines three signals in one report:

- **Heap**: live tracked container/object slots.
- **Stack**: the live Wang function stack.
- **Profile**: inclusive wall time per function, same sampler as `wang pprof`.

It is designed for agents and CI: every mode emits machine-readable data and
never requires a debugger.

## One-shot report

```powershell
wang analysis .
wang analysis examples\tour.wang --json --top 10
```

Text mode runs the program with its normal stdout, then prints the analysis
table. JSON mode captures program stdout into the `stdout` field, so stdout is a
single JSON document:

```json
{
  "format": "wang-analysis/1",
  "status": "exited",
  "calls": 2,
  "live_slots": 0,
  "stack": [],
  "exit_code": 0,
  "error": null,
  "error_detail": null,
  "elapsed_ms": 0.759,
  "stdout": "hello wang, total = 10\n",
  "profile": [
    {"name": "m0::main", "calls": 1, "total_ms": 0.62, "avg_us": 620.0}
  ]
}
```

On a runtime error, `status` is `error`, `error` is the first diagnostic
message, `error_detail` is the rendered diagnostic with file/line/caret and
call-stack notes. The process exits non-zero.

## Live NDJSON endpoint

```powershell
wang analysis . --serve --addr 127.0.0.1:19999 --idle-timeout 60
```

The program runs normally; stdout stays program output. A TCP endpoint accepts
one JSON command per line and replies with one JSON line:

| Command | Reply |
|---|---|
| `{"cmd":"snapshot"}` | full `wang-analysis/1` snapshot |
| `{"cmd":"heap"}` | `live_slots`, `calls`, `updated_ms` |
| `{"cmd":"stack"}` | current function stack, outermost first |
| `{"cmd":"profile"}` | current function profile |
| `{"cmd":"status"}` | status, exit code, error |
| `{"cmd":"quit"}` | `{"event":"bye"}` and closes the server |

Example agent session:

```text
> {"cmd":"stack"}
< {"event":"stack","stack":["m0::main","m0::tick"],"calls":1536}
> {"cmd":"heap"}
< {"event":"heap","live_slots":42,"calls":1536,"updated_ms":1765000000000}
> {"cmd":"quit"}
< {"event":"bye"}
```

`--idle-timeout N` keeps the endpoint alive for `N` seconds after the program
exits so an agent can collect the final snapshot. `0` closes immediately.

## Semantics and limits

- Stack and heap snapshots are published from the interpreter thread; they are
  lock-protected but not a stop-the-world freeze. A sample is a recent
  consistent snapshot, not an atomic pause.
- Heap counts are tracked `Rc` container/object slots, not OS RSS and not
  individual bytes.
- Profile is inclusive wall time. Builtins are attributed to their caller.
- AOT (Cranelift) and wasm do not expose this endpoint yet; only the
  interpreter does.
- The endpoint is plain TCP and has no authentication. Bind to loopback or a
  trusted network only.

### 堆诊断的范围

live_slots 统计当前 VM 线程的存活容器／对象弱槽，不是分配次数、字节数或整个进程的 RSS；不包含其他工作线程的槽。即使不请求快照，VM 也会按当前活跃槽批量清理失效弱引用；它不释放存活对象，不回收引用环，也不改变 ARC 所有权行为。
