# stdlib-fs — 沙箱化跨平台文件系统与 OS 桥接

## Purpose

> 范围：内置包 `fs` / `os` 的签名、沙箱语义、能力令牌、错误分类与平台边界。
> 实现：`crates/wang-core/src/builtins.rs`（`sys.*` 原语）、`crates/wang-core/src/builtin_packages.rs`（注册）、`crates/wang-core/stdlib/fs.wang`、`crates/wang-core/stdlib/os.wang`；测试 `stdlib/tests/fs.test.wang`、`os.test.wang`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-sandbox | 沙箱根与路径 containment | [implemented]（native 解释器） |
| R2-cap | 读 / 写 / 删 / 遍历能力令牌 | [implemented] |
| R3-fs | 文件、目录、流式、元数据、原子写、遍历 | [implemented] |
| R4-os | 环境、参数、cwd、时钟、locale、stdio、平台 | [implemented] |
| R5-error | 错误分类信封与可判定性 | [implemented] |
| R6-boundary | AOT / wasm / 宿主 VFS 边界 | [partial] |

## Requirements

### Requirement: R1-sandbox — 沙箱根与路径校验 [implemented]

每个 VM 必须有沙箱根：默认进程 cwd；`WANG_SANDBOX` 环境变量非空时覆盖。所有路径在 syscall 前 MUST 经过规范化与 containment 校验。

- 规范化必须剥离 Windows `\\?\` 扩展前缀，词法折叠 `.` 与 `..`。
- 词法规范化后的路径 MUST 位于沙箱根之下；逃出根 MUST 返回 `SandboxViolation`，且不得执行任何磁盘写。
- 已存在路径 MUST 再做 realpath（canonicalize）二次校验；symlink 指向根外 MUST 返回 `SandboxViolation`。
- 不存在的写入目标校验已存在的祖先链；祖先被 symlink 引向根外 MUST 返回 `SandboxViolation`。
- 绝对路径（盘符、UNC、`/`）与相对路径一视同仁：落在根外即拒绝。
- 大小写：Windows 比较大小写不敏感，Linux / macOS 敏感；测试必须按平台显式断言。

#### Scenario: R1-sandbox 场景

- **Given** 沙箱根为仓库目录，**When** `fs.read_text("../secret")`，**Then** 信封 `kind == "SandboxViolation"`，文件未被读取。
- **Given** 绝对路径指向根外（Windows `C:/Windows`，POSIX `/etc`），**When** 读取，**Then** `kind == "SandboxViolation"`。
- **Given** 根内 symlink 指向 `..`，**When** 跟随读取，**Then** `kind == "SandboxViolation"`；`lstat` 报告 `is_symlink == true`。

### Requirement: R2-cap — 能力令牌 [implemented]

默认授予 `read` + `write` + `traverse`；`delete` 默认撤销。令牌分四类：`read`、`write`、`delete`、`traverse`；`all` 一次授予全部。

- `read` 守卫读文本 / 读字节 / reader 打开 / `stat`。
- `write` 守卫写文本 / 写字节 / 追加 / 原子写 / writer 打开 / 建目录 / 复制目标 / 重命名 / 建 symlink。
- `delete` 守卫 `remove` / `remove_all`。
- `traverse` 守卫 `walk`。
- 未授权操作 MUST 返回 `PermissionDenied`，且不改动文件。
- `fs.grant(cap)` / `fs.revoke(cap)` 接受上述令牌名；未知令牌名返回 `InvalidPath`。

#### Scenario: R2-cap 场景

- **Given** 默认能力，**When** 删除文件，**Then** `kind == "PermissionDenied"`，文件仍存在。
- **Given** `fs.grant("delete")`，**When** 删除，**Then** 成功。

### Requirement: R3-fs — 文件与目录操作 [implemented]

`fs` MUST 提供：

#### Scenario: R3-fs 场景

- **Given** 8 MB 模式数据，**When** 经 writer 分块写入再经 reader 分块读回，**Then** 总字节数 `8388608`，块数 `128`（64 KB / 块）。
- **Given** 两个已存在文件，**When** `rename(a, b)`，**Then** `b` 内容为原 `a`，`a` 不存在。
- **Given** 目录 `sub/b.txt` 与 `a.txt`，**When** `walk`，**Then** 顺序为 `a.txt`、`sub`、`sub/b.txt`。

**R3-fs 约束与验证依据**

- 路径：`normalize`、`join`、`is_absolute`。
- 读写：`read_text`、`read_bytes`（hex）、`write_text`、`write_bytes`（hex）、`append_text`、`write_text_atomic`。
- 流式：`open_reader`、`open_writer`、`open_append`；`Reader.read_chunk` / `is_eof` / `close`；`Writer.write_chunk` / `close`。
- 元数据：`stat(path, follow)`、`lstat(path)`、`exists`；值含 `size`、`is_file`、`is_dir`、`is_symlink`、`modified`、`permissions`。
- 目录：`mkdir`、`mkdir_all`、`remove`、`remove_all`、`rename`、`copy`、`walk`（递归、按名排序、相对路径）、`temp_dir`、`create_temp`、`symlink`。
- 锁：`lock_exclusive`、`unlock`。

原子写 MUST 写同目录临时文件，`sync_all` 后 rename 覆盖目标；Windows rename 必须能替换已存在文件。临时文件命名不得与目标冲突。

### Requirement: R4-os — 进程环境与时钟 [implemented]

`os` MUST 提供：`env`、`env_all`、`args`、`cwd`、`set_cwd`、`exit`、`now_ms`、`monotonic_ms`、`locale`、`stdio_write`、`platform`。

- `set_cwd` 目标 MUST 过沙箱 containment 校验。
- `monotonic_ms` MUST 单调不回退，与墙钟无关。
- `exit` 直接终止宿主进程；测试与库代码禁止调用。
- `locale` 读取 `LC_ALL` / `LC_MESSAGES` / `LANG`，缺省 `C`。

#### Scenario: 读取当前目录

- **WHEN** 读取当前目录
- **THEN** 通过 os.cwd 返回工作目录。

### Requirement: R5-error — 错误分类 [implemented]

所有 `sys.*` 原语返回 JSON 信封：`ok`（bool）、`kind`（string）、`message`（string）、`path`（string）、`value`（json）。

| `kind` | 语义 |
|---|---|
| `NotFound` | 目标不存在 |
| `PermissionDenied` | 令牌未授予或宿主拒绝 |
| `AlreadyExists` | 目标已存在 |
| `InvalidPath` | 空路径 / 非法编码 / 句柄类型不符 |
| `SandboxViolation` | 路径逃出沙箱根 |
| `IoError` | 其它 IO 错误 |
| `Unsupported` | 当前运行时不提供 |

Wang 层 panic 风格函数失败时抛出 `[kind] message: path`；需要代码判定时使用 `*_result` 信封读取 `kind`。错误信息 MUST 携带路径与类别。

#### Scenario: 文件操作失败

- **WHEN** 文件操作失败
- **THEN** 返回带 kind 和 path 的错误信封。

### Requirement: R6-boundary — 平台与宿主边界 [partial]

- **native 解释器**：R1–R5 全量可用。
- **Wasm**：fs / os 原语返回 `Unsupported`；不直连本机文件系统。
- **AOT（wang2cpp）**：仅 `Sys.FsReadText` 与 `Sys.OsArgs` 为 smoke 最小实现；其余 `sys.*` 在 C++ 运行时抛 `not implemented`，不得宣传为已支持。
- **跨进程文件锁**：[partial] 当前为进程内咨询锁，未接 `flock` / `LockFileEx`。
- **宿主 VFS**：预留 `HostFs` 注入点；Web / Unity 场景 MUST 走宿主虚拟文件系统，未注入时不得直连真实磁盘。
- **locale 系统 API**：[partial] 未接 Windows `GetUserDefaultLocaleName` / macOS 原生 locale。

#### Scenario: 按后端报告可用性

- **WHEN** 按后端报告可用性
- **THEN** 不得把 native 解释器的实现当作所有宿主均已实现。

**R6-boundary 约束与验证依据**

**非目标**

- 不提供文件监视（watch）、文件锁的跨进程强一致语义、配额 / 磁盘额度。
- 不解析或校验符号链接目标的业务权限；只做沙箱 containment。
- 不引入新的语言语法（无 `try` / `Result` 内建类型）；错误判定走信封 JSON。
