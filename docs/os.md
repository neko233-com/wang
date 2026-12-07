# os — 进程环境、参数、时钟与 stdio 桥接

`os` 是内置官方包，`import os;` 不需要 `wang.toml` 依赖。环境变量经宿主钩子读取，嵌入方可注入假环境；`set_cwd` 受 fs 沙箱约束。

## API

| 函数 | 签名 | 说明 |
|---|---|---|
| `env` | `(name: string) -> string` | 读环境变量；未设置返回空串 |
| `env_all` | `() -> json` | 全部环境变量，`[key, value]` 对数组 |
| `args` | `() -> List<string>` | 命令行参数 |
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
| 命令行参数 | ✅ | ✅ | ✅ | 与 `fn main(args: [string])` 同源 |
| cwd / set_cwd | ✅ | ✅ | ✅ | `set_cwd` 过沙箱 containment 校验 |
| 墙钟 / 单调时钟 | ✅ | ✅ | ✅ | 单调时钟进程内基准 |
| locale | ✅ | ✅ | ✅ | **[partial]** 未接 Windows `GetUserDefaultLocaleName` / macOS `locale` 系统 API，仅读环境变量 |
| stdio 桥接 | ✅ | ✅ | ✅ | 复用宿主 `print` / `eprint` |
| `exit` | ✅ | ✅ | ✅ | 直接终止宿主进程 |

## 示例

```wang
import os;

fn main() {
    io.println("platform=" + os.platform());
    io.println("cwd=" + os.cwd());
    io.println("args=" + os.args().len());
    os.stdio_write("stderr", "diagnostic line\n");
}
```

## 回归

```powershell
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\os.test.wang -j 4
```
