# stdlib-bytes — 二进制一等公民 `byte[]` 与零拷贝 `memview`

## Purpose

> 范围：二进制字节序列的运行时表示、字面量、索引/切片语义、拷贝边界、越界行为、与 `string` / `crypto` / `io` / `fs` / `net` 的接驳点，以及解释器与 native AOT 的表示对齐。
> 实现：`crates/wang-core/src/value.rs`（`Value::Bytes` / `Value::MemView`）、`types.rs`（`Type::Bytes` / `Type::MemView`）、`lexer.rs` / `parser.rs` / `ast.rs`（`b"..."` 字面量）、`checker.rs`、`interp.rs`、`builtins.rs`；测试 `crates/wang-core/stdlib/tests/Bytes.test.wang`。

## 总览

| 需求 | 主题 | 状态（本 revision） |
|---|---|---|
| B1-value | `byte[]` 运行时一等表示 | [implemented]（解释器） |
| B2-literal | `b"..."` 字节字面量 | [implemented]（解释器） |
| B3-index | 下标读 / 写、越界显式报错 | [implemented]（解释器） |
| B4-memview | 零拷贝视图、`sub`、写穿透、生命周期校验 | [implemented]（解释器） |
| B5-conv | `as_string` / `as_bytes` / hex 互通 | [implemented]（解释器） |
| B6-io | `Io.ReadBytes` / `Io.WriteBytes` 真字节通路 | [partial]（整文件 `fs.read_byte_buf`/`write_byte_buf` 已通并实测；句柄分块 Rust 内置已实现但未挂 `io` 包 Handle 门面，端到端未测） |
| B7-aot | Cranelift Windows x64 原生字节与视图 | [partial] |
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

#### Scenario: A direct erased array literal carries a proven raw view

- **WHEN** a checked call inside an async function targets an exact synchronous same-module non-specialized helper whose single return is a fresh `[any]` literal, and the pre-erasure proof identifies an element as a raw memview
- **THEN** the checker MUST report `E_VIEW_ASYNC` at the producer call before execution. An independently copied byte buffer or completed scalar in the same literal shape MUST NOT be rejected as a view by this rule.
- This rule does not track arbitrary aggregates, aliases, later stores or reads; it does not change runtime behavior.

### Requirement: B5-conv — 转换边界 [implemented]

字节与字符串转换 MUST 遵守下表的拷贝和编码错误约定。

#### Scenario: B5-conv 场景

- **Given** `b = "héllo".as_bytes()`，**When** `b.as_string()`，**Then** 返回 `"héllo"`，往返一致。
- **Given** 子视图实际字节为 `00 F0 9F 98`，**When** 调 `AsString()`，**Then** VM 和默认 Windows x64 PE 拒绝截断的标量，报错位置为视图内的字节 1，不产出字符串。

**B5-conv 约束与验证依据**

| 操作 | 拷贝？ | 失败行为 |
|---|---|---|
| `bytes.AsString()` / `memview.AsString()` | **拷贝**：合法 UTF-8 产出不受之后写入影响的不可变 `string` | 非法 UTF-8 MUST 报错：`bytes.as_string: invalid UTF-8 at byte {pos}`；位置由实际转换范围的第 0 字节计，指向首个坏序列的起点。**不**用替换字符静默替换 |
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
- `net` 的真字节收发（`Net.TcpSendBytes` / `Net.TcpRecvInto` 等）见 stdlib-network R7。
- sys 信封边界：`sys.*` 原语历史上经 JSON 信封返回；原始 `byte[]` 由专用 sys 槽位直接返回 `Value::Bytes`，不再包进 JSON 字符串做 hex 往返。

### Requirement: B7-aot — native AOT 边界 [partial]

Windows x64 native SHALL 以独立可写字节存储实现字面量、分配、索引、切片、视图和二进制传输；不允许伪装为 hex 或损失 UTF-8 字节。未支持操作必须显式拒绝。

#### Scenario: 实现 native 字节通路后执行同一测试

- **WHEN** 运行字节与 TCP/UDP 回环套件
- **THEN** 切片独立、子视图写穿透、缓冲区窗口之外不变，结果与解释器一致。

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

### Requirement: B8-hosted-buffer — Linux 纯内存缓冲区
Linux hosted native 的纯内存字节操作 MUST 不拉入 Windows 文件系统分派。尚未移植的文件读缓冲入口必须显式拒绝。

#### Scenario: 只使用缓冲区与视图
- **WHEN** 对缓冲区做切片、共享视图和索引写入，不调用文件系统
- **THEN** Linux musl 产物可以链接，执行结果与解释器一致。

### Requirement: B9-posix-file — hosted 文件字节
Linux hosted native MUST 区分 UTF-8 文本读取与二进制读取，二进制不经过 C 串长度计算。纯内存字节操作不得要求文件入口。

#### Scenario: 非文本字节
- **WHEN** 写入含 NUL 和非法 UTF-8 的缓冲区后按缓冲区读回
- **THEN** 长度和每个字节均保持不变。

### Requirement: B10-hosted-net — Linux 字节流
Linux hosted native MUST 在调用方给定的 byte[] 或 memview 窗口内直接收发，先检查偏移与长度，不触及窗口以外的内存。

#### Scenario: 子视图 UDP 截断
- **WHEN** 含零和高位字节的数据报比视图窗口更长
- **THEN** 返回实际写入长度，窗口之外不变，数据报其余部分不作为下一次的输入。

### Requirement: B10-binary-package — 内置二进制编解码
Wang MUST 提供不依赖外部库的 binary 包，在 byte[] 的指定偏移读写 1 到 8 字节大小端整数，支持有符号二补码与 int64 可表示的无符号值。写入须在修改前检查范围，拒绝越界、非法宽度和溢出。Crypto.HexEncode 支持 string、byte[] 和 memview，不能先把任意字节解码成文本。

#### Scenario: 非对齐字段和符号位
- **WHEN** 在非零偏移写入三字节小端和八字节有符号大端字段，或将带 NUL 及非 UTF-8 的子视图编码成十六进制
- **THEN** 字节序、符号及窗口外内容与独立已知向量一致，错误宽度和值不能被截断。

### Requirement: B11-native-bytes — 字节缓冲和 TCP 窗口 [partial]
在 B7 和 Linux hosted 条款指定的平台，Cranelift MUST 支持字节字面量、固定缓冲、拷贝切片、共享子视图、UTF-8 严格转换和 TCP 字节窗口收发。发送循环写完，TCP 接收只写指定区间，返回本次实际字节数。

#### Scenario: 二进制传输
- **WHEN** 切片与子视图分别被写入，或 TCP 收到含零字节的帧
- **THEN** 只有共享视图穿透原缓冲区，字节传输不经文本解码，边界错误必须失败。

### Requirement: B12-byte-annotation — 缓冲区类型标注
宿主解析器 MUST 在类型位置将未限定的 `byte[]` 与 `bytes` 解析为同一缓冲类型。不得将 `[byte]` 一般数组改为缓冲，不扩展到任意 `T[]`，也不得吞掉非空索引表达式。

#### Scenario: 类型位置与索引
- **WHEN** 参数和返回值混用两种缓冲标注，并读取缓冲下标
- **THEN** 两种标注共享存储、反射名均为 `byte[]`，普通数组和索引行为保持原样。

### Requirement: B13-varint — 全宽变长整数

binary MUST 用 Wang 编解码规范的无符号 64 位低组在前的七位变长整数，及先 ZigZag 再变长编码的有符号 int64。按偏移读取一个值，成功提供消耗字节数。截断、非最短编码、溢出、偏移非法时 MUST 返回明确错误，消耗为零，不把后续字段当成本字段。写入先确认整个窗口，容量不足或偏移非法返回零且不改缓冲。

#### Scenario: 有符号最小值
- **WHEN** 编解码 -9223372036854775808
- **THEN** 编码为九个 FF 后接 01，解码消耗十字节，恢复原数。

#### Scenario: 区分可重试和永久错误
- **WHEN** 输入为 80、80 00 或连续十个 80
- **THEN** 分别报告 truncated、non_canonical 和 overflow，只有第一种能靠追加字节补全。

### Requirement: B14-copy — 重叠窗口与完整位模式

binary MUST 在复制前检查两个 byte[] 窗口，重叠复制按原始源字节生效，非法窗口返回 false 且不改目标。显式全宽 uint64 定长入口按大小端传递全部 64 位，不改变原 int64 接口的越界约束。

#### Scenario: 向右覆盖
- **WHEN** 在 abcde 内把起始四字节复制到偏移 1
- **THEN** 得到 aabcd，不是 aaaaa。

### Requirement: B15-put-integer — 可恢复定宽整数写入

binary MUST 以 Wang 实现 `put_int_le`、`put_int_be`、`put_uint_le`、`put_uint_be`。起始位置为零基字节偏移，字段宽度 1 至 8 字节。成功写入指定字节序的精确值并返回宽度，其他字节不变；有符号按二补码，无符号八字节支持 uint64 全域。宽度或偏移非法、目标越界、数值超限一律返回 0，不写任何字节，不触发 Panic。原 write 接口的错误行为不变。

#### Scenario: 三字节有符号与全宽无符号
- **WHEN** 在非零偏移以三字节小端写入 -257，或以八字节大端写入 uint64 最大值
- **THEN** 分别得到 FF FE FF、八个 FF，返回 3 和 8，窗口外哨兵字节原样保留

#### Scenario: 先确认范围再写
- **WHEN** 写入七字节字段的值为 uint64 最大值，或仅剩两字节却要求写入三字节，或偏移为 int32 最大值
- **THEN** 均返回 0，目标缓冲每个字节保持不变

### Requirement: B16-copy-rows — 带步幅的字节行复制

binary MUST 用 Wang 提供 `copy_rows(dst, dst_offset, dst_stride, src, src_offset, src_stride, row_bytes, rows) -> bool`，缓冲为 bytes，其余参数为 int32。第 i 行的起点是本侧 offset 加 i 乘 stride。成功只覆盖每个目标行的前 row_bytes 字节，按调用前的源字节生效，包括同缓冲、不同步幅的重叠区域；不分配临时图像或行副本。此约定不提供并发隔离。

所有数值参数必须非负，两端偏移不得超过各自长度。此后零行或零宽 MUST 直接成功。非空时两侧步幅至少为行宽，最后一行有效数据必须完整落在缓冲中，不要求末行填充。全部检查先于写入，不能依赖溢出后的末地址；非法时 MUST 返回 false 且目标不变。

#### Scenario: 同缓冲向两侧展开

- **WHEN** 对 `abcdefghijklmn` 复制四行、每行两字节，源偏移 3、步幅 2，目标偏移 0、步幅 4
- **THEN** 返回 true，结果为 `decdfgghhikljk`，即使按单一方向复制会破坏未读行。

#### Scenario: 空区域和最后一行

- **WHEN** 零宽、偏移恰为各自缓冲长度，或目标末行短一个字节，或两行之间的步幅为 int32 最大值且越界
- **THEN** 第一种返回 true，后两种返回 false，均不写入；修正目标范围后可以原样重试。

### Requirement: B17-binary16 — 半精度数值字段

`binary_float` MUST 用 Wang 在调用方的 bytes 中读写两字节 IEEE 754 binary16 字段。偏移为零基 int32，允许非对齐，`_le` 小端，`_be` 大端。读取 `read_float16_le/be` 必须把非 NaN 值精确扩为 float32；写入 `write_float16_le/be` 和 `put_float16_le/be` 接收 float32，按最接近值、中点取偶舍入，保留有符号零、次正规值和无穷。绝对值达到 65520 的有限输入舍入为同号无穷。数值 NaN 统一为正静默 NaN，读出 float32 位型 7fc00000，写入 binary16 位型 7e00。原始 NaN 载荷仍由整数接口传递。

单字段操作 MUST 在修改前检查整个两字节窗口，不创建临时字节缓冲。成功写入只改窗口内字节，put 返回 2。负偏移或空间不足时读写入口沿用 `binary: invalid field`；put 返回 0，目标不变。既有 binary32/64 和整数接口不变。

#### Scenario: 非对齐小端、字节序交换和特殊位型

- **WHEN** 小端读取偏移 1 的 01 00、00 80、35 FD，再分别作为大端半精度写入
- **THEN** 读出值分别为 2⁻²⁴、负零、规范静默 NaN，写入 00 01、80 00、7E 00，字段外字节不变

#### Scenario: 进位与中点取偶

- **WHEN** 分别写入 1 + 2⁻¹¹、1 + 3×2⁻¹¹、−2⁻²⁵、最大次正规与最小正规之间的中点、65504 和 −65520
- **THEN** 大端位型依次为 3C00、3C02、8000、0400、7BFF、FC00

#### Scenario: 窗口不足后重试

- **WHEN** 在仅余一字节、负偏移或 int32 最大偏移执行 put，再以有效偏移重试
- **THEN** 前三次均返回 0 且缓冲未变，重试返回 2 且只写目标字段

### Requirement: B18-copy-blocks — 完整块与边缘字节

`binary.copy` MUST 允许任意非负、满足范围的字节偏移，块操作只能读写完整落在对应窗口内的字节，不要求行尾或缓冲末尾有填充。全部检查先于任何写入。无论缓冲相同还是独立，复制效果与调用前截取源窗口再写入完全相同，不得依赖长度成比例的临时副本。

#### Scenario: 不对齐且相距一个字节
- **WHEN** 对同一缓冲在偏移 1 与 2 之间分别向前和向后复制 33 字节，较高窗口止于缓冲末尾
- **THEN** 两个方向的目标都与各自操作前的原始源窗口逐字节一致，外侧字节保持不变。

#### Scenario: 缺一字节
- **WHEN** 任一侧只剩 32 字节，要求复制 33 字节
- **THEN** 返回 false，连可容纳的头两个整块也不写；缩小为 32 后可重试。

### Requirement: Varint reads respect logical byte windows

The signed and unsigned window readers MUST validate the entire half-open byte window before any index or endpoint addition. They use the existing canonical 64-bit rules and return relative size. Invalid windows return `invalid_window`; a legal window with no terminator returns `truncated` unless an in-window byte already proves overflow. Failed size and value are zero. Bytes outside the window cannot affect the result and no input byte is changed.

#### Scenario: The next byte belongs to another logical window
- **GIVEN** one backing contains `AC 02` at an offset, with the current window covering only `AC`.
- **WHEN** the caller reads that window, then retries with both bytes.
- **THEN** the first result is `truncated` with size and value zero; the second returns 300 with size two. The input remains unchanged.

#### Scenario: Preserve existing varint distinctions
- **GIVEN** a legal empty window, an out-of-buffer window, and a ten-byte field whose last byte exceeds the original limit.
- **WHEN** the caller reads each window with the signed or unsigned entry.
- **THEN** an empty window is `truncated`, a bad window is `invalid_window`, and only a window containing the tenth byte reports `overflow`. The legacy full-remainder entries keep `invalid_offset` and their prior decode behavior.
