# stopwatch — 内置毫秒秒表

`stopwatch` 是内置官方包，`import stopwatch;` 不需要 `wang.toml` 依赖。解释器、native AOT、Wasm 与 `.wanglib` 共用同一份源码。

时钟源是 `time.now_ms()`，用于业务计时、请求耗时、帧耗时分段。它不是高精度基准时钟，不用于科学测量。

## API

```wang
import stopwatch;

fn main() {
    let watch = stopwatch.start_new();
    // ... work ...
    io.println(watch.elapsed_ms());
    io.println(watch.elapsed_float_seconds());
    watch.stop();
    io.println(watch.is_running());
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
| `lap_ms()` | `int64` | 距上次 lap 的毫秒，并推进 lap 起点 |
| `is_running()` | `bool` | 是否正在计时 |

### 字段

| 字段 | 类型 | 说明 |
|---|---|---|
| `started_at` | `int64` | 当前段起点，epoch 毫秒 |
| `accumulated` | `int64` | 已停止段的累计毫秒 |
| `running` | `bool` | 计时状态 |
| `last_lap` | `int64` | 上次 lap 的时间点 |

字段公开以便序列化和调试；正常业务用方法，不要直接改字段。

## 与外部 `wang-guava` 的区别

`libraries/wang-guava` 里的 stopwatch 是外部库的历史实现，包名 `wang-guava`，通过 Git/path 依赖引入。新代码优先用内置 `stopwatch`；两者不要混用同一变量类型。

## 回归

```powershell
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\stopwatch.wang -j 4
.\target\debug\wang.exe task test-builtin
```
