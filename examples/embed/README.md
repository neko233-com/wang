# wang-embed 宿主接入示例

本目录是把 Wang 嵌入游戏引擎（Unity / 原生宿主 / 移动 App）的最小对照样例，不要求安装 Unity。

## 文件

| 文件 | 作用 |
|---|---|
| `wang_embed.h` | C 头文件，与 `crates/wang-embed/src/abi.rs` 一一对应 |
| `WangEmbed.cs` | C# P/Invoke 包装：结构体、委托、`WangEngineInstance` 句柄封装 |
| `Demo.cs` | 最小控制台示例：eval、call、注册宿主函数 |

## 构建原生库

仓库根目录：

```powershell
cargo build -p wang-embed --release
```

产物（`target/release/`）：

| 平台 | 产物 |
|---|---|
| Windows x64 / ARM64 | `wang_embed.dll`（同时出 `staticlib`/`rlib`） |
| Linux x64 / ARM64 | `libwang_embed.so`（+ `libwang_embed.a`） |
| macOS arm64 / x64 | `libwang_embed.dylib`（+ `libwang_embed.a`） |

C# 侧无需第三方依赖；`.NET 6+` / Unity 2021+ 均可编译。

## Windows x64 .NET 冒烟

仓库根目录使用 MSVC Rust 和已安装的 .NET SDK 8+：

```powershell
cargo build --locked -p wang-cli -p wang-embed
pwsh -NoProfile -File ./tests/embed-dotnet-hot-reload.ps1
```

脚本用当前 CLI 打包三代真实 `.wanglib`，让 .NET 进程按路径载入当前 Windows DLL。一个实例内 `HotReload` 保留热状态，拒绝不兼容版本并继续服务；只有显式 `LoadBytecode` 才重新初始化全局变量。也验证 C# UTF-8 入参。该测试不等于 Unity/IL2CPP、移动设备或 WebGL 验收。

## Unity 接入步骤（桌面 / 移动端）

1. 按目标平台构建上面的原生库，放到 `Assets/Plugins/<平台目录>/`，在 Inspector 里勾选对应 CPU 与操作系统。
2. 把 `WangEmbed.cs` 放进 `Assets/Scripts/`。
3. 游戏启动时 `WangEngineInstance.Create(singleThread: false)`；每个脚本上下文一个实例，不要跨线程共享同一个句柄（解释器实例非线程安全）。
4. 业务脚本用 `.wanglib` 归档经 `LoadBytecode` 加载；运行期热更走 `HotReload`，失败时旧版本继续服务。
5. 引擎能力（查实体、播音效、改 UI）通过 `RegisterHostFn` 绑定到 Wang 侧的 `extern fn` 声明。
6. 场景退出时 `Dispose()` 释放实例；需要彻底重置全局状态时，销毁旧实例再 `Create` 新实例（domain reload）。

## 边界与未落地项

- **真 Unity WebGL 构建** `[blocked]`：需要 wasm32 目标产物与 JS 宿主桥接；本仓库当前只在宿主模拟层验证了单线程降级语义（见 `crates/wang-embed/tests/embed_test.rs` 的 `single_thread_runs_channel_program_and_degrades_sleep`）。WebGL 下 `go`/`task.launch` 的协作调度队列要等 core 的 wasm32 路径补齐。
- **容器值跨边界** `[partial]`：v1 ABI 只映射标量与字符串；array/list/map/object/json/fn 引用返回 `WANG_ERR_UNSUPPORTED_VALUE`，不做隐式扁平化。
- **FS 沙箱** `[partial]`：`WangConfig.sandbox_root` 与 `allowed_modules` 已落库存储；`fs.*` 内置的真实路径 capability 校验由 FS 车道落地，当前嵌入层不做文件访问拦截。
- **进程级共享注册表**：channel / task / logger 表是 core 层 OnceLock 进程级表；引擎实例自身的全局、函数表、宿主注册表、输出缓冲互不共享。

完整 ABI 表、错误码与语义说明见 [`../../docs/embedding.md`](../../docs/embedding.md)。
