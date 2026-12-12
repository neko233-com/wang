# fs — 沙箱化跨平台文件系统

`fs` 是内置官方包，`import fs;` 不需要 `wang.toml` 依赖。所有路径先规范化，再校验是否落在沙箱根内；越界操作在触碰磁盘前返回错误信封，不改动任何文件。

底层原语是 `sys.*`（`crates/wang-core/src/builtins.rs`），Wang 层 API 在 `crates/wang-core/stdlib/fs.wang`。

## 沙箱模型

- **沙箱根**：默认进程 cwd；环境变量 `WANG_SANDBOX` 非空时覆盖。根目录在首次访问时惰性确定。
- **规范化**：剥离 Windows `\\?\` 扩展前缀；词法折叠 `.` / `..`；绝对路径（盘符、UNC、`/`）单独判定。
- **containment 校验**：
  - 词法规范化后的路径必须位于沙箱根之下，否则 `SandboxViolation`。
  - 已存在路径解析 realpath（canonicalize）后二次校验；symlink 指向根外同样判 `SandboxViolation`。
  - 解释器跟随指回祖先目录的符号链接也返回 `SandboxViolation`，包括指向根内父目录的循环；`lstat` 仍可查看链接本身。
  - 不存在的写入目标只校验已存在的祖先链；祖先被 symlink 引向根外判 `SandboxViolation`。
- **大小写**：Windows 路径比较大小写不敏感，Linux / macOS 敏感；测试按平台显式断言。
- **宿主 VFS 注入点**：Rust 侧预留 `HostFs` 钩子（`builtins.rs`）。Web / Unity 等宿主应注入虚拟文件系统；未注入时 native 解释器走本机文件系统（受沙箱约束），Wasm 运行时返回 `Unsupported`。

## 能力令牌（capability）

默认授予 `read` + `write` + `traverse`；`delete` 默认撤销。

| 令牌 | 守卫的操作 |
|---|---|
| `read` | 读文本 / 读字节 / 打开 reader / `stat` |
| `write` | 写文本 / 写字节 / 追加 / 原子写 / 打开 writer / 建目录 / 复制目标 / 重命名 / 建 symlink |
| `delete` | `remove` / `remove_all` |
| `traverse` | `walk` 列目录 |

`fs.grant(cap)` / `fs.revoke(cap)` 接受 `read` / `write` / `delete` / `traverse` / `all`。未授权操作返回 `PermissionDenied`，且不改动文件。

## 错误分类

`fs` 包调用的 `Sys.Fs*` 原语返回 JSON 信封：

```json
{ "ok": false, "kind": "SandboxViolation", "message": "...", "path": "...", "value": null }
```

| `kind` | 触发条件 |
|---|---|
| `NotFound` | 目标不存在 |
| `PermissionDenied` | 能力令牌未授予，或宿主拒绝 |
| `AlreadyExists` | 目标已存在（如重复 `mkdir`） |
| `InvalidPath` | 空路径、非法 hex 负载、句柄类型不符等 |
| `SandboxViolation` | 路径词法或 realpath 逃出沙箱根 |
| `IoError` | 其它底层 IO 错误 |
| `Unsupported` | 当前运行时（如 Wasm）不提供该能力 |

包内 panic 风格函数在失败时抛出 `[kind] message: path` 形式的运行时错误；需要代码判定时调用 `*_result` 变体读取信封。

## API

### 路径

| 函数 | 签名 | 说明 |
|---|---|---|
| `normalize` | `(path: string) -> string` | 规范化为沙箱内绝对路径 |
| `join` | `(a: string, b: string) -> string` | 拼接并规范化 |
| `is_absolute` | `(path: string) -> bool` | 是否绝对路径（平台语义） |
| `root` | `() -> string` | 当前沙箱根 |

### 读写

| 函数 | 签名 | 说明 |
|---|---|---|
| `read_text` | `(path: string) -> string` | 整文件读为 UTF-8 字符串 |
| `read_text_result` | `(path: string) -> json` | 读文本，返回错误信封 |
| `read_bytes` | `(path: string) -> string` | 整文件读为小写 hex 字符串（旧 hex 通路，保留兼容） |
| `read_byte_buf` | `(path: string) -> byte[]` | 整文件读为原始字节序列，不经 hex / UTF-8 有损转换 |
| `write_text` | `(path: string, text: string) -> void` | 覆盖写文本 |
| `write_bytes` | `(path: string, hex: string) -> void` | 覆盖写 hex 解码后的字节（旧 hex 通路，保留兼容） |
| `write_byte_buf` | `(path: string, data: byte[]) -> void` | 覆盖写原始字节序列 |
| `append_text` | `(path: string, text: string) -> void` | 追加文本 |
| `write_text_atomic` | `(path: string, text: string) -> void` | 同目录临时文件 + rename 覆盖；中断不留损坏目标 |

### 流式

| 类型 / 函数 | 说明 |
|---|---|
| `open_reader(path) -> Reader` | 打开只读流 |
| `open_writer(path) -> Writer` | 打开截断写流 |
| `open_append(path) -> Writer` | 打开追加写流 |
| `Reader.read_chunk(max: int64) -> string` | 读一块；`is_eof()` 标记流结束 |
| `Reader.close() -> void` | 关闭 reader |
| `Writer.write_chunk(data: string) -> int64` | 写一块，返回字节数 |
| `Writer.close() -> void` | 关闭 writer |

### 元数据

| 函数 | 签名 | 说明 |
|---|---|---|
| `stat` | `(path: string, follow: bool) -> json` | 元数据；`follow=true` 解析 symlink |
| `lstat` | `(path: string) -> json` | 不跟随 symlink，报告链接本身 |
| `exists` | `(path: string) -> bool` | 路径是否存在 |

`stat` / `lstat` 值字段：`size`（`int64`）、`is_file`、`is_dir`、`is_symlink`、`modified`（epoch 毫秒 `int64`）、`permissions`（Unix mode 位；Windows 映射为 `0o444` / `0o644`）。

### 目录与条目

| 函数 | 签名 | 说明 |
|---|---|---|
| `mkdir` | `(path: string) -> void` | 建单级目录 |
| `mkdir_all` | `(path: string) -> void` | 递归建目录 |
| `remove` | `(path: string) -> void` | 删除文件或空目录 |
| `remove_all` | `(path: string) -> void` | 递归删除 |
| `rename` | `(from: string, to: string) -> void` | 重命名 / 覆盖目标 |
| `copy` | `(from: string, to: string) -> void` | 复制文件 |
| `walk` | `(path: string) -> List<string>` | 递归列出相对路径，目录内按名排序 |
| `temp_dir` | `(prefix: string) -> string` | 在沙箱 `.wang-tmp` 下建唯一目录 |
| `create_temp` | `(prefix: string) -> string` | 在沙箱 `.wang-tmp` 下建唯一空文件 |
| `symlink` | `(target: string, link: string) -> void` | 建 symlink；目标校验仍受沙箱约束 |

### 锁

| 函数 | 签名 | 说明 |
|---|---|---|
| `lock_exclusive` | `(path: string) -> int64` | 独占锁句柄 |
| `unlock` | `(handle: int64) -> void` | 释放锁 |

> **[partial]** 跨进程文件锁：当前实现是进程内咨询锁（句柄槽持有文件打开句柄），尚未接 `flock` / `LockFileEx`。同进程内重复加锁返回 `AlreadyExists`。

## 能力矩阵

| 能力 | Windows | Linux | macOS | 沙箱语义 |
|---|---|---|---|---|
| 路径规范化 / 拼接 / 绝对判定 | ✅ | ✅ | ✅ | 词法 containment；剥离 `\\?\` |
| 读文本 / 读字节 | ✅ | ✅ | ✅ | 读令牌；realpath 二次校验 |
| 写文本 / 写字节 / 追加 | ✅ | ✅ | ✅ | 写令牌；目标祖先链校验 |
| 原子写（临时文件 + rename） | ✅ | ✅ | ✅ | rename 覆盖已存在目标；临时文件同目录 |
| 流式 reader / writer | ✅ | ✅ | ✅ | 句柄进程内登记；关闭即释放 |
| `stat` / `lstat` / `exists` | ✅ | ✅ | ✅ | 默认 lstat 语义；跟随需显式 `follow: true` |
| 建目录 / 递归建目录 | ✅ | ✅ | ✅ | 写令牌 |
| 删除 / 递归删除 | ✅ | ✅ | ✅ | 删令牌（默认撤销） |
| 重命名 / 复制 | ✅ | ✅ | ✅ | 写令牌；两端均过 containment |
| `walk` 递归遍历 | ✅ | ✅ | ✅ | 遍历令牌；只列沙箱内条目 |
| 临时目录 / 临时文件 | ✅ | ✅ | ✅ | 落在沙箱 `.wang-tmp` 下 |
| symlink 创建 / 识别 | ✅ | ✅ | ✅ | 不跟随；跟随解析逃逸判 `SandboxViolation` |
| 独占锁 | [partial] | [partial] | [partial] | 进程内咨询锁；跨进程 OS 锁未接 |
| 宿主 VFS 注入 | [planned] | [planned] | [planned] | 预留 `HostFs` 钩子；未注入不走虚拟层 |
| Wasm 运行时 | ❌ | ❌ | ❌ | 返回 `Unsupported` |

## 示例

```wang
import fs;

fn main() {
    fs.write_text("notes.txt", "hello wang");
    let text = fs.read_text("notes.txt");
    Io.Println(text);

    let entries = fs.walk(".");
    var i: int64 = 0;
    while i < entries.len() {
        Io.Println(entries.get(i as int32));
        i += 1;
    }
}
```

## Windows x64 原生 AOT：包缓存与子进程

`import fs;` 里的 `fs.exists(path)` 与内置函数 `Fs.Exists(path)` 不同。前者通过 `Sys.FsExists` 使用上述沙箱和读权限；后者与解释器的 `Path::exists` 一样，直接按进程路径检查文件和目录，返回布尔值，不解包 JSON。原生实现使用 UTF-16 路径，遇到重解析点时跟随目标；缺失、不可访问或含 NUL 的路径返回 `false`。不要用后者进行权限判断。

`import os;` 的 `os.exec(program, argv, cwd)` 调用 `Sys.Exec`，返回 `{code, stdout, stderr}`，不是文件操作信封。原生 AOT 用 `CreateProcessW` 启动受信任的可执行文件，不拼接 shell 脚本。空工作目录表示继承；参数按 Windows CRT 规则转义，可包含空参数、空格、引号与尾随反斜线。子进程标准输入接 NUL，标准输出和错误分别读入 UTF-8 字符串；非零退出码照实返回。启动失败时 `code = -1` 且 `stderr` 含诊断，具体措辞可能不同于解释器。

这个原生分支不支持直接执行 `.bat` / `.cmd`，拒绝内嵌 NUL 和过长命令行。每条输出流限制为 16 MiB；超限继续排空管道，最终显式返回 `-1`，不将截断数据当作成功。没有超时机制。子进程和 `Fs.Exists` 不受 `fs` 能力令牌约束，仅适合可信本地工具。此处不承诺其他平台、Wasm 或 wang2cpp 行为。

## 回归

```powershell
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\fs.test.wang -j 4
.\target\debug\wang.exe test tests\native-fs.test.wang -j 1
.\target\debug\wang.exe test tests\native-fs.test.wang --native -j 1
```

## 多个解释器 VM 的权限生命周期

每次新建原生解释器根 VM 时独立创建 read、write、traverse 三项默认授权，delete 关闭。热重载保持授权。该 VM 的任务与协程在自己的调度器内共享这一组令牌，任何一方授权或撤销对同组后续调用生效；并行测试和其他根 VM 互不修改授权。未知令牌不产生部分修改。

此处只隔离令牌，不把同一进程中的 VM 当成隔离不可信代码的安全边界。文件句柄注册表、根路径配置、咨询锁和进程环境并未随令牌拆分；不影响独立 AOT 游戏进程或 Wasm。用 `cargo test -p wang-core --test fs_grants` 复验。
