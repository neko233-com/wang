# stopwatch — 内置毫秒秒表

`stopwatch` 是内置官方包，`import stopwatch;` 不需要 `wang.toml` 依赖。解释器、native AOT、Wasm 与 `.wanglib` 共用同一份源码。

时钟源是 `Time.NowMs()`，用于业务计时、请求耗时、帧耗时分段。默认宿主采用系统墙钟，不保证单调，也不用于高精度基准测量。

## API

```wang
import stopwatch;

fn main() {
    let watch = stopwatch.start_new();
    // ... work ...
    Io.Println(watch.elapsed_ms());
    Io.Println(watch.elapsed_float_seconds());
    watch.stop();
    Io.Println(watch.is_running());
}
```

### 顶层函数

| 函数 | 返回 | 说明 |
|---|---|---|
| `stopwatch.create()` | `Stopwatch` | 创建未启动秒表，累计 0 |
| `stopwatch.start_new()` | `Stopwatch` | `create().start()`，创建并立即启动 |

### `Stopwatch` 方法

| 方法 | 返回 | 说明 |
|---|---|---|
| `start()` | `Stopwatch` | 未运行时开始计时；已运行则原样返回 |
| `stop()` | `Stopwatch` | 停止并把本段耗时累加；未运行则原样返回 |
| `reset()` | `Stopwatch` | 清零并停止 |
| `restart()` | `Stopwatch` | 清零后立即启动 |
| `elapsed_ms()` | `int64` | 累计毫秒；运行中实时追加当前段 |
| `elapsed_seconds()` | `int64` | `elapsed_ms() / 1000`，向下取整 |
| `elapsed_float_seconds()` | `float64` | 秒的浮点表示 |
| `lap_ms()` | `int64` | 自上次结算起的运行毫秒，不计暂停时间 |
| `is_running()` | `bool` | 是否正在计时 |

### 结算分段

`lap_ms()` 只结算有效运行时间，不会启动或停止秒表。新建或清零后立即读取为 0。停表后第一次读取返回上次分段之后尚未结算的尾段，再次读取为 0；如果不读就恢复，尾段会保留，暂停时间不会进入下一段。

```wang
import stopwatch;

fn main() {
    let watch = stopwatch.start_new();
    // 第一段工作
    let first = watch.lap_ms();
    watch.stop();
    // 暂停期间，业务进度不计时
    watch.start();
    // 第二段工作
    watch.stop();
    let rest = watch.lap_ms();
    AssertEq(first + rest, watch.elapsed_ms());
    AssertEq(watch.lap_ms(), 0);
}
```

在同一轮计时、宿主时钟不回退且计数未溢出时，停止并取完尾段后，所有分段之和等于累计耗时。该性质不要求每段至少经过一个毫秒刻度。

### 字段

| 字段 | 类型 | 说明 |
|---|---|---|
| `started_at` | `int64` | 运行时为本段起点；暂停后为冻结时刻；清零后为 0 |
| `accumulated` | `int64` | 已停止段的累计毫秒 |
| `running` | `bool` | 计时状态 |
| `last_lap` | `int64` | 有效分段起点，恢复时平移以扣除暂停时间 |

字段公开以便序列化和调试；正常业务用方法，不要直接改字段。字段布局不变，但旧版停止状态没有记录冻结时刻，无法可靠还原未结尾段。读取旧的停止态快照时，先保存所需累计值，再调用 `reset()` 或 `restart()` 重新计时。

## 与外部 `wang-guava` 的区别

`libraries/wang-guava` 里的 stopwatch 是外部库的历史实现，包名 `wang-guava`，通过 Git/path 依赖引入。新代码优先用内置 `stopwatch`；两者不要混用同一变量类型。

## 回归

```powershell
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\Stopwatch.test.wang --strict -j 2
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\Stopwatch.test.wang --strict --native -j 2
```

[Windows 局部验证及原始失败对照](../openspec/changes/freeze-active-stopwatch-laps/verification.md)
