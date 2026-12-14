# Foshan Windows x64：MINSTD 有界回放

基线 `44ce80352a97e0bf67695c69dc392b7044437d9a`，隔离工作树；仅本包、登记及消费组。未执行整仓、其他平台、引擎、发布或统计随机性验收。

## 注册和实际运行

- 先用上一版 CLI 核对四个改动 Wang 文件的 `format --check`，并将测试、示例临时改为相对路径导入源码，分别通过检查。使用四个已校验的本机运行时对象，以独立缓存、dev 无调试信息、关闭增量运行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`，保留原有编译警告。新 CLI SHA-256 `7F2A87C468B59CF5E5A50A78FD0520BA83A886D7992EA44F18B6923292943D5F`；核对包含四个运行时对象和 minstd.wang 的完整字节。
- `cargo test --locked --offline -p wang-core --lib -j 2 builtin_packages::tests -- --test-threads=1` 通过 2/2。目录 25→26，只追加 minstd，原生仅增加源登记。
- `wang check <file> --json` 对包测试和回放示例通过，均为 wang-check/1、ok、两个模块、无诊断。分别执行 `wang test crates/wang-core/stdlib/tests/minstd.test.wang --strict -j 1`、`wang test examples/tests.test.wang test_minstd_spawn_checkpoint --strict -j 1`，及两者增加 `--native` 的版本，VM 和 PE 均为 6/6、1/1。包括最大 int64 跳步、非法状态/步数、两次拒绝后重试和上界极值。
- `wang run examples/replay_spawns.wang`、`wang build-lib examples/replay_spawns.wang -o target/minstd-evidence/spawns.wanglib` 后运行归档、`wang build examples/replay_spawns.wang --no-plugins -o target/minstd-evidence/pe` 后运行 replay_spawns.exe。三者分别打印 641、1003、221，三行共 13 字节，LF 结尾。检查每个本次生成的独立 PE 文件 MZ/PE/AMD64 标识。归档 SHA-256 `DEE6D1657478678628E4734F3225E2CE96ACB6EBCEBB48D78903C2CE8B79C3B1`；示例 PE SHA-256 `CBC99184398788BF9E862C91E03E845E9DD1ED06DBDB8290D0D916CD2867C082`。
- 自有命令按句柄设置期限并等待退出，Cargo 420 秒，库测试和 oracle VM 各 65 秒，其他 CLI、PE 与 Python 各 40 秒；30 个进程退出码均为 0，按 PID 和启动时间复核无残留。OpenSpec 严格校验只针对 replay-minstd-streams、stdlib-minstd。

## 标量路径的效应与计数

以下 hot.wang 内部逐步推进 10000 次，再与直接定位比较。用 `wang check hot.wang --json` 验证跨模块标量路径，step、advance 和 replay 的 `@NoAlloc @Pure @Deterministic @NoPanic` 均通过；只有 step 额外标有 `@NoBlock`。用 `wang analysis hot.wang --json` 检查实际执行，wang-analysis/1、exit_code=0、step 调用 10000 次、advance 一次、live_slots=0。VM 的存活槽不是分配次数。

```wang
import minstd;

@NoAlloc @Pure @Deterministic @NoPanic
fn replay(seed: int64) -> int64 {
    var at = seed;
    var i: int64 = 0;
    while (i < 10000) {
        at = minstd.step(at);
        i += 1;
    }
    if (at != minstd.advance(seed, 10000)) { return 0; }
    return at;
}

fn main() -> int32 {
    if (replay(1) != 399268537) { return 19; }
    return 0;
}
```

以 `wang build <file> --no-plugins -o <dir>` 生成 PE，在运行这些 PE 时单独设 `WANG_AOT_MEMSTATS=1`。hot 的 Wang arena 计数 alloc_n=0、alloc_bytes=0；把入口替换为下列 class 对照为 2 次、112 字节。实际 replay_spawns 示例（含三次结构返回、断言及打印）为 6 次、336 字节。此结果不定位这 6 次的来源，也不保证 draw_below、VM 或宿主进程零分配。

```wang
class Probe {
    state: int32;
}

fn main() -> int32 {
    let value = new Probe { state: 48271 };
    if (value.state != 48271) { return 19; }
    return 0;
}
```

## 独立整数对照

将下段保存为 oracle.wang，分别 `wang run oracle.wang`、`wang build oracle.wang --no-plugins -o oracle-pe` 后运行 oracle.exe。两者 stdout 逐字节一致。以原始 LF 和无 BOM 文本保存为 oracle.txt，运行同目录下方 Python 标准库程序。512 个不同状态各对照一个单步、两个大跳转、四个抽取结果；2,048 次抽取中有 382 次预算耗尽、222 次拒绝后成功。共 7,680 个整数、59,264 字节，SHA-256 `edf004b5901ee2053600e79625a354f46bde72ca0a5491661f8bb217567b5f2c`。

```wang
import minstd;

fn emit(state: int32, bound: int32, budget: int32) {
    let draw = minstd.draw_below(state, bound, budget);
    Io.Println(draw.state);
    Io.Println(draw.index);
    Io.Println(draw.consumed);
}

fn main() {
    var i: int32 = 1;
    while (i <= 512) {
        let state = i * 4194301;
        let s = state as int64;
        Io.Println(minstd.step(s));
        Io.Println(minstd.advance(s, 9223372036854775807 - s));
        Io.Println(minstd.advance(s, s * s));
        emit(state, 1073741824, 1);
        emit(state, 1073741824, 2);
        emit(state, state, 64);
        emit(state, 2147483646, 1);
        i += 1;
    }
}
```

```python
from pathlib import Path
import hashlib

m = 2147483647
values = []
exhausted = 0
rejected_then_accepted = 0
for i in range(1,513):
    s = i*4194301
    values.extend((48271*s % m, pow(48271, 2**63-1-s, m)*s % m, pow(48271,s*s,m)*s % m))
    for bound,budget in ((2**30,1),(2**30,2),(s,64),(m-1,1)):
        full_buckets = (m-1)//bound
        state = s
        for used in range(1,budget+1):
            state = (state*48271)%m
            bucket,index = divmod(state-1,bound)
            if bucket < full_buckets:
                values.extend((state,index,used))
                rejected_then_accepted += int(used > 1)
                break
        else:
            values.extend((s,-2,0))
            exhausted += 1

expected = "".join(f"{v}\n" for v in values).encode("ascii")
got = Path(__file__).with_name("oracle.txt").read_bytes()
if got != expected:
    raise ValueError("wrong replay bytes")
print(len(values),len(got),exhausted,rejected_then_accepted,hashlib.sha256(got).hexdigest())
```
