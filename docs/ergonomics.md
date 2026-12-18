# Ergonomics 实测：Wang vs C++ vs Rust

用三个同等功能的小程序，按可核对的行数与本机实测耗时，对比三种语言的书写负担。
所有示例在 `ergonomics/` 目录下，数字都能对回源码。

> 结论先行（诚实版）：**样板行与显式所有权标注 Wang 占优；但总行数 Wang 并非处处更短**——
> 场景 A（3D 变换）Wang 反而最长，原因是 Wang 没有定长数组聚合初始化，矩阵要靠 while 循环填零。
> 逐项数据见第 4 节，不凑漂亮表格。

## 1. 环境与口径

- 机器：Windows x64，MSVC 14.44.35207（`cl`，需先经 `vcvars64.bat` 初始化），`rustc 1.100.1`，Wang 为本仓库 `target/debug/wang.exe`。
- 三个场景：
  - **A 3D 变换**：`Vec3` + `Mat4`，平移 / 绕 Y 轴旋转 90° / 缩放，作用于点 `(1,2,3)`，输出结果坐标。三语言同一套列主序矩阵约定，结果必须一致。
  - **B mutex 计数器**：4 线程各自增 1000，最终值正确。
  - **C FFI 创建设备**：调 `D3D12CreateDevice(nullptr, D3D_FEATURE_LEVEL_11_0, IID_ID3D12Device, &device)`，走到“创建设备”即可。
- **未压行**：所有示例按正常人写法展开（循环、字段、函数各占一行），没有把三行逻辑压成一行链式调用，也没有删掉正常的中间变量。

### 统计定义（数字按这套口径数）

1. **总行数**：非空行、非 `//` 纯注释行的物理行数。空行与纯注释不计入。
2. **样板行**：与场景行为无关、只为满足语言/工具链而存在的行：
   - import / use / `#include` / extern 声明行；
   - 类型声明行：struct/class 头与其字段行；
   - `unsafe` 块、`#[repr(C)]`、`#[derive(...)]`、`#[link(...)]` 等属性行；
   - 错误处理与生命周期胶水：`.unwrap()`、`Release()`、RAII guard 声明、链接 pragma。
3. **显式生命周期 / 借用标注数**：Rust 的 `&` / `&mut` / 原始指针 `*` / 补偿性 `.clone()` / `Arc<Mutex<T>>` 包装；C++ 的引用 `&` / 指针 `*` / `std::move` / `unique_ptr`。算术乘法里的 `*` 不计入。**Wang 计 0**（待实测 FFI 草图里的 `ptr` 占位类型不计入，落地后按当时 ABI 复核）。
4. **手写头文件 / 绑定数**：手写的 FFI 声明块或绑定单元数量；SDK 自带头文件、bindgen 产物不算。Wang 计 0。
5. **额外构建步骤数**：写出源码到看到结果之间，除“保存文件”外需要的非显然动作（工具链环境激活、清单文件、链接参数、头文件路径）。
6. **构建到看到结果**：秒表测进程从启动到退出；每个程序 3 次取中位数。C++ 区分“冷命令行（每次重载 vcvars）”与“稳态（环境已加载后 cl 本体）”两段，因 vcvars 初始化占大头。

### 未落地项（如实标注）

- **Wang B**：`sync` facade 源码已在 stdlib（`crates/wang-core/stdlib/Sync.wang`），但本快照两端都未跑通，示例标 `[待实测]`：
  - 解释器：协程式调度，main 阻塞在 `ch.receive()`，worker 协程得不到调度，挂起（>120 s 无输出）；
  - native AOT：构建成功，运行退出码 1，报 `wang: [IoError] unknown sys operation`（sync sys 尚未接进 native runtime）。
- **Wang C**：DLL FFI 的 native thunk（`LoadLibraryW` + `GetProcAddress`）尚未接线，状态见 `docs/ffi.md` 的 `[partial]`。块语法已能解析，但未绑定的 extern 调用走宿主拒绝路径。示例为目标语法，标 `[待实测]`，未运行。
- 复测入口：FFI 通了之后跑 `build/ffi_probe.wang`，native 能打出 pid 即表示 thunk 已接线；sync 两端接通后回补场景 B 的计数输出。

## 2. 场景 A：3D 变换

源码：
- Wang：`ergonomics/wang/a_transform.wang`
- C++：`ergonomics/cpp/a_transform.cpp`
- Rust：`ergonomics/rust/a_transform.rs`

### 2.1 Wang（解释器 + native AOT 各一次）

```
$ wang run ergonomics/wang/a_transform.wang
result=4.0,4.0,2.0000000000000004

$ wang build-bin ergonomics/wang/a_transform.wang --backend native -o build/ergo-a
$ build/ergo-a/a_transform.exe
result=4.0,4.0,2.0000000000000004
```

两端逐字节一致。

### 2.2 C++

```
$ cl /std:c++17 /EHsc /O2 a_transform.cpp
$ a.exe
result=4,4,2
```

### 2.3 Rust

```
$ rustc -O --edition 2021 a_transform.rs -o a.exe
$ a.exe
result=4,4,2.0000000000000004
```

三语言结果一致（`%g` / 默认 Display 的浮点显示宽度不同，数值相同）。

## 3. 场景 B：mutex 保护计数器

源码：
- Wang：`ergonomics/wang/b_mutex.wang`（`[待实测]`）
- C++：`ergonomics/cpp/b_mutex.cpp`
- Rust：`ergonomics/rust/b_mutex.rs`

### 3.1 C++

```
$ cl /std:c++17 /EHsc /O2 b_mutex.cpp
$ b.exe
count=4000
```

### 3.2 Rust

```
$ rustc -O --edition 2021 b_mutex.rs -o b.exe
$ b.exe
count=4000
```

### 3.3 Wang（待实测）

按 `sync.wang` 既有 facade + 句柄写法（`Task.Launch` 只能传可拷贝标量/数组，互斥量与计数器以 `int64` 句柄跨线程传递）：

```wang
import sync;

fn worker(mutex_h: int64, counter_h: int64, ch: Channel<int>) {
    var i: int64 = 0;
    while (i < 1000) {
        Sys.SyncMutexLock(mutex_h, 1000);
        Sys.SyncAtomI64Add(counter_h, 1, "seq_cst");
        Sys.SyncMutexUnlock(mutex_h);
        i += 1;
    }
    ch.send(1);
}

fn main() {
    let mtx = sync.mutex();
    let counter = sync.atomic_i64(0);
    let ch: Channel<int> = Channel.Create(4);
    ...
}
```

本快照实测记录（均未得到正确计数）：

- 解释器：挂起，>120 s 无输出（协程式调度，main 阻塞在 `ch.receive()`）。
- native AOT：`build-bin` 构建成功，运行退出码 1：`wang: [IoError] unknown sys operation`。

## 4. 场景 C：FFI 创建设备（D3D12）

源码：
- Wang：`ergonomics/wang/c_ffi_d3d12.wang`（`[待实测]`）
- C++：`ergonomics/cpp/c_ffi_d3d12.cpp`
- Rust：`ergonomics/rust/c_ffi_d3d12.rs`

### 4.1 C++

```
$ cl /std:c++17 /EHsc /O2 c_ffi_d3d12.cpp
$ c.exe
device=ok
```

### 4.2 Rust

未引 `windows-rs`，手写 `#[link(name="d3d12")]` extern 块与 `Guid` 结构（IID_ID3D12Device = `189819f1-1db6-4b57-be54-1821339b85f7`）。

```
$ rustc -O --edition 2021 c_ffi_d3d12.rs -o c.exe
$ c.exe
device=ok
```

### 4.3 Wang（待实测）

```wang
extern "d3d12.dll" {
    fn D3D12CreateDevice(adapter: ptr, feature_level: int64, riid: ptr, device: ptr) -> int32;
}
```

## 5. 行数与标注统计

### 5.1 场景 A：3D 变换

| 语言 | 总行数 | 样板行 | 借用/所有权标注 | 手写绑定 | 额外步骤 | 构建到结果（中位数） |
|---|---:|---:|---:|---:|---:|---|
| Wang | 79 | 6 | 0 | 0 | 0（`wang run`）；1（native `build-bin`） | run 98 ms；native 559 ms |
| C++ | 64 | 9 | 3（`const Mat4&` ×3） | 0 | 2（激活 MSVC 环境 + cl） | 冷命令行 7557 ms；稳态 cl 本体 ~534 ms；运行 147 ms |
| Rust | 71 | 9 | 8（`&Mat4` ×3 形参 + `&` ×5 实参） | 0 | 1（rustc + edition） | 770 ms |

**A 的诚实说明**：Wang 总行数 79，高于 C++ 64、Rust 71。样板行 Wang 更低（6 vs 9），差距来自矩阵初始化——Wang 没有定长数组聚合初始化（C++ `std::array<double,16>{}`、Rust `[0.0;16]` 一行清零），`identity()` 必须用 while 循环 push 16 个零再回填对角线，这部分计入业务行。

### 5.2 场景 B：mutex 计数器

| 语言 | 总行数 | 样板行 | 借用/所有权标注 | 手写绑定 | 额外步骤 | 构建到结果（中位数） |
|---|---:|---:|---:|---:|---:|---|
| Wang `[待实测]` | 27 | 1 | 0 | 0 | 0 | 未测：解释器挂起；native `unknown sys operation` |
| C++ | 20 | 6 | 1（`auto& t`） | 0 | 2 | 冷命令行 7126 ms；稳态 cl ~534 ms |
| Rust | 20 | 6 | 4（`Arc<Mutex<_>>` ×1、`.clone()` ×1、`*` 解引用 ×2） | 0 | 1 | 1047 ms |

Rust 样板：`use` ×1、Arc 包装 ×1、`.clone()` ×1、三处 `.unwrap()`（两处锁、一处 join）。
C++ 样板：4 个 `#include`、全局 `std::mutex` 声明、`lock_guard` 声明。

### 5.3 场景 C：FFI 创建设备

| 语言 | 总行数 | 样板行 | 借用/所有权标注 | 手写绑定 | 额外步骤 | 构建到结果（中位数） |
|---|---:|---:|---:|---:|---:|---|
| Wang `[待实测]` | 6 | 2 | 0 | 0 | 0 | 未测 |
| C++ | 14 | 5 | 2（`ID3D12Device*` ×1、`&device` ×1） | 0（用 SDK 头 `d3d12.h`） | 2 | 冷命令行 6934 ms；稳态 cl ~534 ms |
| Rust | 38 | 14 | 7（原始指针 `*mut/*const` ×5、`&` ×1、`&mut` ×1） | 1（手写 extern 块 + `Guid` 结构） | 1 | 697 ms |

Rust C 的 14 行样板：`#[repr(C)]` ×1、`Guid` 头 + 4 字段 ×5、`#[link]` ×1、extern 块头 ×1、extern 签名 ×4、`unsafe` 块 ×2。

### 5.4 汇总（已实测的六个程序）

| 维度 | Wang | C++ | Rust |
|---|---|---|---|
| 样板行合计（A+B+C 可测部分） | 6（仅 A 可测） | 20 | 29 |
| 借用/所有权标注合计 | 0 | 6 | 19 |
| 手写 FFI 绑定 | 0 | 0 | 1 |
| 额外步骤（典型） | 0–1 | 2 | 1 |

## 6. Wang DX 本机实测

### 6.1 冷启动到首帧

| 负载 | 命令 | 3 次耗时 | 中位数 |
|---|---|---|---:|
| `examples/hello.wang`（小负载） | `wang run hello.wang` | 72 / 89 / 67 ms | **72 ms** |
| BlackEngine `src/demo_cube.wang`（真实负载，640×360 两帧 + 320×180 一帧） | native AOT `demo_cube.exe` | 2021 / 1450 / 1367 ms | **1450 ms** |

- `hello.wang` 输出：`hello wang, total = 10`。
- `demo_cube.wang` native 输出：

  ```
  frame 320x180: triangles=32 drawn=16 culled=16 pixels=13258 shadow_texels=262144 ms_setup=4 ms_raster=7
  frame_hash_320x180=-7582065361986335
  frame_time_320x180_ms=13
  wang: [NotFound] filesystem operation failed: build/shots/cube.png
  ```

- **解释器跑 demo_cube 未在观察窗口内完成**（>180 s、CPU 持续占用）；BlackEngine 源码头注本身也写明“`wang run` 在 640×360 下太慢，请走 `build-bin` native”。因此真实负载一栏报的是 native AOT 冷启动，不是解释器。

### 6.2 增量 `wang check` 单文件

改一行后重跑 `wang check <file>`，3 次：82 / 67 / 66 ms，**中位数 67 ms**。

### 6.3 编译错误质量抽样（5 条真实错误）

探针在 `build/ergo-err/`。每条核对三要素：错误码、span（行列）、一行修复建议。

| # | 探针 | 错误原文 | 错误码 | span | 修复建议 |
|---|---|---|---|---|---|
| 1 | `e1_type.wang:2` | `error: type mismatch: expected int64, found 1.5` | 无 | 有（`e1_type.wang:2:18` + caret） | 无 |
| 2 | `e2_ident.wang:2` | `error: unknown variable missing_var` | 无 | 有（`2:16` + caret） | 无 |
| 3 | `e3_undef_fn.wang:2` | `error: unknown function undefined_fn` | 无 | 有（`2:16` + caret） | 无 |
| 4 | `e4_semi.wang:3` | `error: expected ';' after expression; found '}'` | 无 | 有（`3:1` + caret） | 无 |
| 5 | `e5_arity.wang:2` | `error: Math.Cos expects 1 argument(s), found 0` | 无 | 有（`2:13` + caret） | 无 |

**评估**：5 条都带文件:行:列与 caret 指向；**均无错误码**（没有 `E_XXX` 编号），**均无一行修复建议**（没有 “did you mean”、没有建议替换）。另注：e1 把标注 `int` 报成 `expected int64`，类型名提示与语言 Go 风格全称基线存在出入。

## 7. 结论

**Wang 占优的维度：**
- 样板行：三个可测场景里 Wang A 样板 6 行，低于 C++/Rust 的 9 行；没有 include/use/derive/属性行。
- 借用与所有权标注：Wang 为 0；Rust B/C 需要 Arc、clone、原始指针与 `unsafe`，C++ 需要引用/指针显式标注。
- 构建步骤：`wang run` 零清单零参数；native 一条 `build-bin`。
- 小负载冷启动 72 ms，单文件 check 中位数 67 ms。

**Wang 不占优 / 如实记录的维度：**
- **总行数场景 A 反而最长**（79 vs C++ 64 / Rust 71）：缺定长数组聚合初始化，矩阵清零要手写 while 循环。这是语言表达力缺口，不是写法问题。
- **构建速度不敌 Rust**：native AOT 构建中位数 559 ms，Rust `rustc -O` 697–1047 ms 接近；但解释器直跑 98 ms 的开发循环明显更快。C++ 冷命令行 7 s 量级主要是 vcvars 环境重载，稳态 cl 本体约 0.5 s，不应算作编译器慢。
- **错误信息仍偏粗**：有 span，无错误码、无修复建议。
- **场景 B/C 的 Wang 版本尚未实测**：B 的 `sync` facade 源码已入库，但解释器协程调度下 rendezvous 挂起、native 缺 sync sys 接线；C 的 DLL FFI thunk 未接线。两端接通后必须回补计数与 pid 输出，当前数字只代表目标语法草稿，不代表可运行状态。

## 8. 复现命令

```powershell
# Wang
.\target\debug\wang.exe run ergonomics\wang\a_transform.wang
.\target\debug\wang.exe build-bin ergonomics\wang\a_transform.wang --backend native -o build\ergo-a

# C++（先经 vcvars64.bat）
cl /std:c++17 /EHsc /O2 ergonomics\cpp\a_transform.cpp
cl /std:c++17 /EHsc /O2 ergonomics\cpp\b_mutex.cpp
cl /std:c++17 /EHsc /O2 ergonomics\cpp\c_ffi_d3d12.cpp

# Rust
rustc -O --edition 2021 ergonomics\rust\a_transform.rs -o a.exe
rustc -O --edition 2021 ergonomics\rust\b_mutex.rs -o b.exe
rustc -O --edition 2021 ergonomics\rust\c_ffi_d3d12.rs -o c.exe
```
