# Windows 局部证据：到期时间轮询

Foshan，基准 `85e780ef5d96a5675961d8291277f9e19c9ec6f2`。使用同一个已保留的 Wave16 CLI，SHA-256 `91B8639CCBDF9FD0307B05DEDFD9BCB981DCD015CB79E3E7CAFBB18EA975B3F6`。本组没有运行 Cargo 或重建内置库注册表。**旧版本使用内置导入，候选使用显式源码路径。** 内置分发路径的验证属于合并组。

## 源选择

逐字节确认旧 CLI 嵌入了基准 heap、timer。将原 `examples/room_timers` 的清单、src 和 tests 复制到空的 `target/timer-evidence/local`。向其中的 src 放入两个候选 Wang 源，向 tests 放入对应 `*.test.wang` 及 `examples/tests.test.wang`（命名为 `sample.test.wang`）。仅在副本中把 `import heap;` 和 `import timer;` 改为 `import "heap.wang" as heap;` 和 `import "timer.wang" as timer;`，tests 中的文件名用 `../src/` 前缀。还原这两处替换后核对文本，未变更其他源码。归档 `wanglib/1` 的四个模块名及逐文件 source 与副本完全相同。

- heap 原文件及绑定副本：`0C94E28D730F192519FF5E2682268FB505814E6870200C0C430604EEB0D8A077`。
- timer 原文件：`D12593133457C781C1091C46ECFC7F6791DBB60A9666A12725714B9B7765887F`；绑定副本：`650F6308DDE592FAFA128928FC29B16BF29909074ECA2BD956AD2790C4E922CC`。
- 归档包含 `src/main.wang`、`src/room.wang`、`src/timer.wang`、`src/heap.wang`，SHA-256 `CF7CD6593F190F93A07F7A871AA4F8A5EDFD01D549C62C8F6B5C4774FDE947A2`。

## 分配对照

在下方程序中分别把 COUNT 替换为 0 和 4096。基准放在清单之外，候选放在副本 src 并按上述规则改导入。用同一 CLI `build <file> --no-plugins -o <独立目录>` 生成 x64 PE，检查 MZ、PE 签名和机器码 0x8664，按构建输出文件名运行（清单内为 `room-timers.exe`）。仅对子进程启用 `WANG_AOT_MEMSTATS=1`。

| 版本 | 轮数 | alloc_n | alloc_bytes | stdout |
|---|---:|---:|---:|---:|
| 基准 | 0 | 38 | 2576 | 0 |
| 基准 | 4096 | 49190 | 2755088 | 90112 |
| 候选 | 0 | 38 | 2576 | 0 |
| 候选 | 4096 | 38 | 2576 | 90112 |

两版 4096 轮另用 VM 执行，摘要都为 90112。这个探针的 16384 次纯查询，额外分配由 49152 次、2752512 字节降为 0 次、0 字节。不是静态 NoAlloc 证明，不包含推进、事件交付、队列创建或其他负载的分配保证。

```wang
import timer;

fn main() {
    let empty = timer.schedule(0, 2);
    let queue = timer.schedule(10, 2);
    Assert(queue.after("save", 7));
    Assert(queue.after("kick:bob", 21));
    let count: int32 = COUNT;
    var digest: int64 = 0;
    for i in 0..count {
        digest += empty.next_due_ms() + empty.wait_ms();
        digest += queue.next_due_ms() + queue.wait_ms();
    }
    AssertEq(digest, 22 * (count as int64));
    AssertEq(empty.len(), 0);
    AssertEq(queue.len(), 2);
    Io.Println(digest);
}
```

## 行为验证

源与测试四个文件格式通过；四个定向测试文件的 `wang-check/1` 均无诊断。VM、原生各通过 heap 6/6、timer 6/6、房间 2/2、示例的 test_room_frame_budget 1/1，无跳过、失败或原生不支持。旧内置包 VM、显式候选 VM、归档及原生的两行输出与房间 README 逐字节一致；stdout SHA-256 `3EB3AE3D6B1D5A9F21171CABF3AA1225D63FD79E014D89C06AC0C5720B6C877A`。

复核命令（pwsh 7，`$w` 为上述 CLI 路径，使用每个进程至多 45 秒的句柄级超时）：

```powershell
$r = 'target/timer-evidence/local'
foreach ($name in 'heap','timer','room','sample') {
    $case = "$r/tests/$name.test.wang"
    & $w check $case --json
    $cmd = @('test',$case)
    if ($name -eq 'sample') { $cmd += 'test_room_frame_budget' }
    & $w @cmd --strict -j 1
    & $w @cmd --strict --native -j 1
}
& $w run examples/room_timers
& $w run $r
& $w build-lib "$r/src/main.wang" -o target/timer-evidence/room.wanglib
& $w run target/timer-evidence/room.wanglib
& $w build $r --no-plugins -o target/timer-evidence/consumer
& ./target/timer-evidence/consumer/room-timers.exe
openspec validate avoid-timer-poll-snapshots --strict
openspec validate stdlib-heap --type spec --strict
openspec validate stdlib-timer --type spec --strict
```

核对全部 33 份直接受控子进程退出记录，未见同 PID 和启动时间的进程残留。不含跨平台、全仓或发布验证。
