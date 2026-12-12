# stdlib-bytes — 二进制一等公民 `byte[]` 与零拷贝 `memview`

## Purpose

> 范围：二进制字节序列的运行时表示、字面量、索引/切片语义、拷贝边界、越界行为、与 `string` / `crypto` / `io` / `fs` / `net` 的接驳点，以及解释器与 native AOT 的表示对齐。
> 实现：`crates/wang-core/src/value.rs`（`Value::Bytes` / `Value::MemView`）、`types.rs`（`Type::Bytes` / `Type::MemView`）、`lexer.rs` / `parser.rs` / `ast.rs`（`b"..."` 字面量）、`checker.rs`、`interp.rs`、`builtins.rs`；测试 `crates/wang-core/stdlib/tests/bytes.test.wang`。

## 总览

| 需求 | 主题 | 状态（本 revision） |
|---|---|---|
| B1-value | `byte[]` 运行时一等表示 | [implemented]（解释器） |
| B2-literal | `b"..."` 字节字面量 | [implemented]（解释器） |
| B3-index | 下标读 / 写、越界显式报错 | [implemented]（解释器） |
| B4-memview | 零拷贝视图、`sub`、写穿透、生命周期校验 | [implemented]（解释器） |
| B5-conv | `as_string` / `as_bytes` / hex 互通 | [implemented]（解释器） |
| B6-io | `Io.ReadBytes` / `Io.WriteBytes` 真字节通路 | [partial]（整文件 `fs.read_byte_buf`/`write_byte_buf` 已通并实测；句柄分块 Rust 内置已实现但未挂 `io` 包 Handle 门面，端到端未测） |
| B7-aot | Cranelift native 表示与逐字节一致 | [planned]（native 侧显式 `unsupported`，不回退解释器） |
| B8-wasm | wasm 目标 | [planned]（触及即显式报错） |

## Requirements

### Requirement: B1-value — 运行时表示 [implemented]

运行时 MUST 将字节数组表示为一等值，不得使用十六进制文本替代底层缓冲区。

#### Scenario: B1-value 场景

- **Given** `let b = b"abc";`，**When** `Reflect.TypeOf(b)`，**Then** 返回 `"byte[]"`。
- **Given** 两个名字绑定到同一个 `byte[]`（赋值 / 传参），**When** 经其中一个写入下标，**Then** 另一个绑定读到相同写入结果（共享可变 buffer）。

**B1-value 约束与验证依据**

- `byte[]` 是一等值，运行时表示为 `Value::Bytes(Rc<RefCell<Vec<u8>>>)`。底层 buffer 被引用计数共享；对一个 `byte[]` 的下标写入作用于其唯一底层 buffer。
- `memview` 表示为 `Value::MemView { data: Rc<RefCell<Vec<u8>>>, offset: usize, len: usize }`。视图**不持有独立字节副本**，只持有底层 buffer 的强引用（保证 buffer 在视图存活期间不被回收）外加 `(offset, len)` 窗口。
- `byte[]` 登记进被动弱槽注册表（与 `Array` / `List` 同通道，仅供 `wang analysis` 读存活诊断）；S0 后无循环回收器扫描。`memview` 直接持有底层 buffer 的强 `Rc`，buffer 在视图存活期间不被引用计数释放。
- 类型检查期：`Type::Bytes`（显示名 `byte[]`）、`Type::MemView`（显示名 `memview`）。类型标注名解析：`"byte[]"` 与别名 `"bytes"` 都映射到 `Type::Bytes`；`"memview"` 映射到 `Type::MemView`。

### Requirement: B2-literal — 字节字面量 [implemented]

本项 MUST 遵守以下行为与支持边界：

- `b"..."` 产出 `byte[]`：字符串转义规则与普通字符串一致（`\n` `\t` `\r` `\0` `\\` `\"` `\{` `\}` `\u{...}`），转义后的字符按 UTF-8 编码成字节；`\u{...}` 码点落进对应 UTF-8 字节序列。
- 不支持插值：`b"...{expr}..."` 中的 `{expr}` 按字面文本处理（与 raw string 同规则），不做表达式展开。
- `hex"..."` 字面量形式为 [planned]；当前十六进制构造走 `Crypto.HexDecodeBytes(hex)`。

#### Scenario: B2-literal 场景

- **Given** `let b = b"A\x41\n";`，**When** 取长度与各字节，**Then** 长度为 4，字节依次为 `0x41 0x41 0x0A`。

### Requirement: B3-index — 下标读写与越界 [implemented]

字节数组 MUST 按无符号字节读写并检查下标边界。

#### Scenario: B3-index 场景

- **Given** `b = b"abc"`，**When** 读 `b[1]`，**Then** 返回 `98`；**When** 写 `b[1] = 120`，**Then** `b` 内容为 `axc`。
- **Given** 长度 3 的 `b`，**When** 读 `b[3]`，**Then** 运行时报 `byte[] index 3 out of bounds (length 3)`，程序终止，不返回默认值。
- **Given** `b = b"abcdef"`，**When** `b.slice(2, 5)`，**Then** 返回独立 `byte[]` `cde`；修改返回副本不影响原 buffer。

**B3-index 约束与验证依据**

- 下标读 `b[i]` 返回该字节的无符号值（`int64`，范围 `0..=255`）。
- 下标写 `b[i] = v`：`v` 按 `0..=255` 截断写入；越界下标 MUST 显式报错，**不得静默截断、不得返回 0**。
- 越界报错原文（解释器与 AOT 对齐措辞）：
  - `byte[] index {i} out of bounds (length {n})`
  - `memview index {i} out of bounds (view length {n})`
- 负下标 MUST 报同样的越界错误，不做负索引回绕（不像 Python）。
- `byte[].slice(start, end)` 返回一个**独立拷贝**的 `byte[]`；`start..end` 左闭右开；`start < 0`、`end > len`、`start > end` MUST 报错。
- 没有 `b[2..5]` 中缀切片语法；切片走 `slice(start, end)` 方法（中缀范围切片 [planned]，解析器需在 `Index` 内接受 `Range`）。

### Requirement: B4-memview — 零拷贝视图 [implemented]

memview MUST 共享原缓冲区并限制可访问范围。

#### Scenario: B4-memview 场景

- **Given** `b = b"abcdef"`，`v = b.view()`，`w = v.sub(2, 5)`，**When** `w.set(0, 120)`（`x`），**Then** `b[2] == 120`，`v[2] == 120`，`w[0] == 120`（写穿透到同一 buffer）。
- **Given** 上述 `w`，**When** 访问 `w[3]`，**Then** 报 `memview index 3 out of bounds (view length 3)`。

**B4-memview 约束与验证依据**

- 构造：`bytes.view()` 返回覆盖整个 buffer 的 `memview`；`view.sub(start, end)` 返回覆盖子窗口的新 `memview`，仍是零拷贝。
- 写穿透：`view.set(i, v)` / `view[i] = v` 直接写入底层 buffer；写完后原 `byte[]` 与其它视图 MUST 能看到该写入。这是“不发生拷贝”的可测证据。
- 读：`view.get(i)` / `view[i]`；`view.len()` 返回视图窗口长度（不是底层 buffer 长度）。
- 生命周期：视图持有底层 buffer 的强 `Rc`，只要视图存活 buffer 就不被回收；`sub` 的窗口相对视图自身的 `(offset, len)` 再裁剪。
- 越界：相对视图窗口越界 MUST 报错；`sub(start, end)` 的 `start < 0`、`end > view.len()`、`start > end` MUST 报错。
- 视图不暴露能改变底层 buffer 长度的操作（无 push / 扩容）；扩容只能在原 `byte[]` 上进行，现有视图窗口随之失效为越界（不自动收缩）。

### Requirement: B5-conv — 转换边界 [implemented]

字节与字符串转换 MUST 遵守下表的拷贝和编码错误约定。

#### Scenario: B5-conv 场景

- **Given** `b = "héllo".as_bytes()`，**When** `b.as_string()`，**Then** 返回 `"héllo"`，往返一致。
- **Given** 含 `0xFF` 的 `byte[]`，**When** 调 `as_string()`，**Then** 报非法 UTF-8 错误，不产出乱码 string。

**B5-conv 约束与验证依据**

| 操作 | 拷贝？ | 失败行为 |
|---|---|---|
| `bytes.as_string()` | 零拷贝尝试：仅当字节是合法 UTF-8 时产出 `string`（底层仍是同一 `Vec<u8>`，字符串按需要解引用） | 非法 UTF-8 MUST 报错：`bytes.as_string: invalid UTF-8 at byte {pos}`，**不**用替换字符静默替换 |
| `string.as_bytes()` | **拷贝**：产出独立 `byte[]`，后续写 bytes 不影响原 string | 永不失败 |
| `Crypto.HexEncode(value) -> string` | 读拷贝为十六进制文本；运行时接受 `string` / `byte[]` / `memview` | 检查期 / AOT 类型当前只按 `string` 形参校验；传 `byte[]` 仅解释器放行（[partial] 类型打通） |
| `Crypto.HexDecodeBytes(hex) -> byte[]` | 解码进新 `byte[]` | 非法 hex MUST 报错，与现有 `hex_decode` 同口径 |
| `bytes` 与 `string` 直接 `+` 拼接 | 不支持；MUST 在检查期报错，要求显式 `as_string()` / `as_bytes()` | — |

### Requirement: B6-io — 真字节通路 [partial]

已接通的二进制 I/O MUST 保持原始字节，不得经 UTF-8 有损往返。

#### Scenario: B6-io 场景

- **Given** 写入 8 MiB 随机字节，**When** 经 `Io.WriteBytes` 写出再 `Io.ReadBytes` 读回，**Then** 长度一致、逐字节相等；中间产物无 hex 字符串。

**B6-io 约束与验证依据**

- 现状（改动前）：所有二进制通路走小写十六进制字符串，二进制体积 2× 膨胀且经 UTF-8 有损往返。
- 新增接驳点（解释器）：
  - `Io.ReadBytes(handle, n) -> byte[]`：经新增 sys 原语读取原始字节，产出 `byte[]`，**不经 hex**。
  - `Io.WriteBytes(handle, bytes: byte[]) -> int64`：直接写出原始字节，返回写入字节数，**不经 hex 编码**。
  - `fs.read_byte_buf(path) -> byte[]` / `fs.write_byte_buf(path, bytes)` 真字节整文件往返（`fs.wang` 包装层经专用 sys 槽位直返 `Value::Bytes`，已实测往返一致）。
- 既有 hex 通路（`fs.read_bytes` 返回 hex、`Net.TcpSendHex/recv_hex`）**保留不删**，作为过渡期兼容；新代码优先用 `byte[]` 通路。
- `net` 的真字节收发（`Net.TcpSendBytes` / `tcp_recv_bytes`）为 [planned]：本轮不扩展 net 命名空间。
- sys 信封边界：`sys.*` 原语历史上经 JSON 信封返回；原始 `byte[]` 由专用 sys 槽位直接返回 `Value::Bytes`，不再包进 JSON 字符串做 hex 往返。

### Requirement: B7-aot — native AOT 边界 [planned]

- 解释器语义是基准；native（Cranelift）与 wasm 后端 MUST 与解释器逐字节一致。
- 本 revision：native 代码生成遇到 `Value::Bytes` / `Value::MemView` 构造、字面量或内置调用时，MUST 显式报 `native: <file> unsupported: byte[]/memview is not lowered in the native backend yet`，计入 unsupported；**禁止**静默回退解释器、禁止把字节当 hex 字符串伪装成功。
- 完整 lowering（buffer 运行时类型、视图偏移量、写穿透、GC 登记）为 [planned]，阻塞项：`runtime_types.c` 需新增 bytes/view 堆类型与槽位，Cranelift 需生成下标读写与 `sub` 的偏移算术。

#### Scenario: 实现 native 字节通路后执行同一测试

- **WHEN** 实现 native 字节通路后执行同一测试
- **THEN** 结果与解释器逐字节一致。

### Requirement: B8-wasm 边界 [planned]

本项 MUST 遵守以下行为与支持边界：

- wasm 目标触及 `byte[]` / `memview` 时显式报不可用；不在 wasm 侧做静默降级。wasm 冒烟自本仓库门禁起即为可选项。

**非目标**

- 不引入指针 / 借用模型；`memview` 是 GC 托管窗口，不是裸指针。
- 不改变现有 hex 字符串二进制协议（net 二进制协议）的行为；不删除 `*_hex` 接口。
- 不做 `byte[]` 的泛型容器化（不是 `List<byte>` 的特化）；不提供迭代器协议（for-each 仍 [planned]）。

#### Scenario: 在未支持字节视图的 wasm 后端使用视图

- **WHEN** 在未支持字节视图的 wasm 后端使用视图
- **THEN** 显式报错。
