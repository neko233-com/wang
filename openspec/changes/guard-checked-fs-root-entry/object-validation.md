# FS checked root A：仅编译的依赖核验

仅适用于私有源 `e1adb363376d7c3a3cfd11990e3f1267e3f0a1de`（tree
`6e7e3305fa9267202aeb7da613e6fa052a96feb5`），在 [内核提取](kernel.md)
后为单个翻译单元增加互斥的 **object-only** 入口。2026-12-15 04:00:50 UTC，
Foshan 本机，仅一次 MSVC 14.44.35207 Hostx64/x64：

```text
cl /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /DWANG_PRIVATE_FS_ROOT_OBJECT_V1=1 /c <src/runtime.c> /Fofs-root-v1.obj
```

输入是私有树 `crates/wang-aot/src/runtime.c` 的绝对路径；未使用历史投影脚本。
输出在独立目录。未运行汇编器、链接器、Cargo、应用、Hosted 或默认对象的第二次编译。
`runtime.c` 相对 `7d8082a` 只增加 20 行选择守卫与空行，未定义私有宏时仍走原路径。
这是源码层面的分支对照，不证明目标字节、调试位置、缓存键等价。

## 产物与强引用

`fs-root-v1.obj`，263928 字节，SHA-256
`B80AC552F7872A24081903D59D07822C851520E3A4E0FDA25F91CC172E81824F`。
AMD64 `0x8664`，1058 节，3294 条符号记录（去辅助项 2236），3730 个重定位。
符号 #105 `wang_private_fs_root_object_v1` 是只读节 #35
`.rdata`（`0x40501040`）内偏移 0 的外部链接常量，不是 PE 导出或可调用启动表。
104 字节内 13/13 槽各一个 `IMAGE_REL_AMD64_ADDR64`，加数全零，目标均为真实
`.text$mn`（`0x60501020`）静态函数（storage=3、type=0x20、value=0）。

| 偏移 | 符号编号 | 目标 | 节 | 字节 |
| ---: | ---: | --- | ---: | ---: |
| 0 | 66 | `wk_exec_init` | 22 | 162 |
| 8 | 75 | `wk_exec_current` | 25 | 200 |
| 16 | 78 | `wk_graph_key` | 26 | 6 |
| 24 | 69 | `wk_exec_lock` | 23 | 188 |
| 32 | 72 | `wk_exec_unlock` | 24 | 153 |
| 40 | 84 | `fsra_arm_locked` | 28 | 249 |
| 48 | 87 | `fsra_issue_locked` | 29 | 439 |
| 56 | 90 | `fsra_revoke_locked` | 30 | 266 |
| 64 | 81 | `wk_timer_reap_locked` | 27 | 516 |
| 72 | 93 | `fsra_balance_locked` | 31 | 709 |
| 80 | 102 | `wk_fs_after_ms_v2` | 34 | 2911 |
| 88 | 96 | `wk_fs_register_join_v2` | 32 | 2055 |
| 96 | 99 | `wk_fs_cancel_v2` | 33 | 1266 |

从节 #35 仅沿实际 COFF 重定位正向遍历，闭包 94 节、74 个函数名、18 个外部
Win32 符号（不是运行调用图，不推测间接调用或优化掉的边）：

- `VirtualAlloc`、`InitializeCriticalSection`、`EnterCriticalSection`
- `LeaveCriticalSection`、`GetLastError`、`AcquireSRWLockExclusive`
- `ReleaseSRWLockExclusive`、`WakeAllConditionVariable`、`CreateThread`
- `CloseHandle`、`TlsAlloc`、`TlsSetValue`
- `TlsGetValue`、`CreateEventA`、`SetEvent`
- `WaitForSingleObject`、`GetTickCount64`、`GetCurrentThreadId`

#210、#224 中 `CreateThread` 各与 `wk_fs_receive_v2` 的引用同节，#277 中与
`wk_fs_deadline_thread` 同节；#258 另有后者一对但不在闭包内。对象定义仍有
`wang_thread_id` (#186)、`wang_task_failure_pending` (#181)、
`wang_task_record_panic` (#182)、`wang_cancel_check` (#125)，均在闭包外，
不是已检验的 TLS 授权。未见未解内部 `wk_*`、`fs_*`、`fsra_*`、`wang_*`，
也无 `main`、`mainCRTStartup`、旧 spawn、drain、Join、Cancel、AfterMs
或旧调度主路径。全对象 50 条 UNDEF 不能当成闭包的 18 条：
其中 `__chkstk` (2 个引用) 仍需真实同源 `src/chkstk.asm` 栈探测，
`memcpy` / `memset`（各 7 个）仍需 `src/linker/coff.rs` 的真实内建实现；
`_fltused` 同对象 #52 有定义且无引用。`.drectve` 只有空白。未证明符号实际解析、
库/栈完整或任何可链接镜像。

## 进程与复核索引

60 秒上限，私有 Job 在放行前仅含 PID 83300。编译器自身 962 ms exit 0，
stdout 11 字节 `runtime.c\r\n`，stderr 0 字节，均达 EOF，无编译超时。
随后给 2 秒退出宽限，核实同一 Job 唯一余员 PID 51220，未推断其程序身份；
只终止本 Job 的余员，合计 3009 ms 已回收、Active=0。**不是整 Job 自然退出。**
此清理与被编代码的生命周期无关。

本地只读回执集 `fs-root-object-e1adb363`，SHA-256（不随产品分发）：

| 文件 | SHA-256 |
| --- | --- |
| index.json | `FE821B555397BC33C2A5FE5459D48B7DDE6CACA94C6F39E62A82B89C24CF885D` |
| inputs.json | `68B04D1F24C7F8AB7A182AE0A59AD63528D869962804E6DAE664E134254A844D` |
| cl.json | `84D804B96040E2B17F556F304A4DD9BD9408088EAD99F3D55714BA3B991C84F1` |
| coff.json | `89ABDD6C24C658383116FB4BEDC7D222F71BB356B612344545C1EBF92EB14601` |

`index.json` 同时索引启动/退出、原始双流和门禁脚本；`cl.json` 记录实际工具、
依赖、参数与归属。没有发布、替换或安装对象。没有执行授权/撤权、取消、
业务失败、R/N 返还或计时服务退出。该版本 worker 自行关闭句柄，
**关闭不代表线程退出**；没有生产启动者、物理退出证明或根失败清账证明。
