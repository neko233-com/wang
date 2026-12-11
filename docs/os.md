# os — 进程环境、参数、时钟与 stdio 桥接

`os` 是内置官方包，`import os;` 不需要 `wang.toml` 依赖。环境变量经宿主钩子读取，嵌入方可注入假环境；`set_cwd` 受 fs 沙箱约束。

## API

| 函数 | 签名 | 说明 |
|---|---|---|
| `env` | `(name: string) -> string` | 读环境变量；未设置返回空串 |
| `env_all` | `() -> json` | 全部环境变量，`[key, value]` 对数组 |
| `args` | `() -> List<string>` | 命令行参数，不含启动器可执行文件；解释器跳过 `wang.exe` 与脚本路径，native 产物只跳过自身 exe（详见下方“命令行参数语义”） |
| `cwd` | `() -> string` | 当前工作目录 |
| `set_cwd` | `(path: string) -> void` | 切换工作目录；目标必须在沙箱根内，否则 `SandboxViolation` |
| `exit` | `(code: int64) -> void` | 以指定退出码终止宿主进程；仅 CLI 入口使用，测试禁止调用 |
| `now_ms` | `() -> int64` | 墙钟 epoch 毫秒 |
| `monotonic_ms` | `() -> int64` | 单调时钟毫秒，不回退，与墙钟无关 |
| `locale` | `() -> string` | 当前 locale（`LC_ALL` / `LC_MESSAGES` / `LANG`，缺省 `C`） |
| `stdio_write` | `(stream: string, text: string) -> void` | 写 `"stdout"`（默认）或 `"stderr"` |
| `platform` | `() -> string` | `windows` / `linux` / `macos` |

## 平台差异

| 能力 | Windows | Linux | macOS | 备注 |
|---|---|---|---|---|
| 环境变量读取 | ✅ | ✅ | ✅ | 经宿主 `env` 钩子；`env_all` 走本机环境 |
| 命令行参数 | ✅ 解释器 / ✅ native(Win) | ✅ 解释器 | ✅ 解释器 | native freestanding 仅 Windows 接线；Linux/macOS 命令行捕获未落地 |
| cwd / set_cwd | ✅ | ✅ | ✅ | `set_cwd` 过沙箱 containment 校验 |
| 墙钟 / 单调时钟 | ✅ | ✅ | ✅ | 单调时钟进程内基准 |
| locale | ✅ | ✅ | ✅ | **[partial]** 未接 Windows `GetUserDefaultLocaleName` / macOS `locale` 系统 API，仅读环境变量 |
| stdio 桥接 | ✅ | ✅ | ✅ | 复用宿主 `print` / `eprint` |
| `exit` | ✅ | ✅ | ✅ | 直接终止宿主进程 |

## 命令行参数语义

`Os.Args()` 暴露的是“传给脚本/产物的参数”，永远不含启动器可执行文件本身。

- **解释器** `wang run script.wang -- a b`：进程 argv 为 `[wang.exe, script.wang, a, b]`，`Os.Args()` 返回 `[a, b]`（`skip(2)`，跳过 `wang.exe` 与脚本路径）。
- **native AOT 产物**（`build-bin --backend native`，Windows x64）：进程 argv 为 `[product.exe, a, b]`，`Os.Args()` 返回 `[a, b]`（`skip(1)`，只跳过自身 exe）。
- 两端口径一致：不含启动器。Windows freestanding 入口不接 CRT argc/argv，运行时从 `GetCommandLineA` 重解析命令行（引号内空格保留）；Linux/macOS freestanding 命令行捕获尚未接线，native 产物此时返回空列表，随对应启动链路一并落地。

### native 透传冒烟

`examples/args_smoke.wang` 打印 `argc=<n>` 与每个 `argv[i]=<value>`。解释器与 native 产物逐行对齐：

```powershell
# 解释器（脚本参数必须放在 `--` 之后）
.\target\debug\wang.exe run examples\args_smoke.wang -- --mode bench

# native 产物
.\target\debug\wang.exe build-bin examples\args_smoke.wang --backend native --no-plugins -o build\args-smoke
.\build\args-smoke\args_smoke.exe --mode bench
```

两边均应为：

```text
argc=2
argv[0]=--mode
argv[1]=bench
```

> **已知 CLI 体验缺口（parity gap）**：`wang run script.wang --mode x` 会被 CLI 参数解析拒绝（`unexpected argument '--mode'`），必须写成 `wang run script.wang -- --mode x`，`--` 之后的参数才透传给脚本。native 产物没有这层 CLI，直接把参数传给 exe 即可。

## 示例

```wang
import os;

fn main() {
    Io.Println("platform=" + Os.Platform());
    Io.Println("cwd=" + os.cwd());
    Io.Println("args=" + Os.Args().len());
    os.stdio_write("stderr", "diagnostic line\n");
}
```

## 回归

```powershell
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\os.test.wang -j 4
```
