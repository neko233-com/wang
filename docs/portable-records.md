# 宿主可移植记录 V1

这是 `wang-embed` 的显式数据边界，不是运行时对象内存镜像、`.wanglib`、热更快照或 native ABI 布局。格式与平台字节序、字段偏移、类名和模块路径无关。当前在 Windows x64 真 DLL/C 宿主跨进程验证；没有宣称 Android、iOS、Web、Unity 或 BlackEngine 接入。

## 声明与演进

```wang
@WangRecord(id = "game.room", version = 2)
@WangReservedField(id = 2, wire = "bool")
class Room {
    @WangField(id = 1)
    health: int32;
    @WangField(id = 3)
    title: string;
}
```

只支持非泛型 `class` 的 bool、定宽有符号/无符号整数、有限 float32/float64 和 UTF-8 string。普通 `wang check` 验证该注解、ID 和字段类型（`E_RECORD_SCHEMA_INVALID`）。独立类可只标 `@WangRecord`；同时标 `@WangSchema` 时共享字段编号和墓碑，记录 ID、版本及热更判定仍各自独立。热更可继续使用 bytes/JSON 与 `@default`；它们不是记录 V1 的格式或缺失字段规则。

- 写入已安装声明的实际版本和全部活动字段；不写墓碑。字段重排、改名和纯冷进程类名变更无需改变既有 wire 字节。
- 退役字段推荐用 `wire` 固定旧字段类型。只接受 `bool`、`int8/16/32/64`、`uint8/16/32/64`、`float32/64`、`string` 的准确拼写（如 `int64`，不是 `int`）。它只影响记录读取和演进检查，即使同一类另有热更 schema。为兼容旧声明，只写 `id` 仍允许读入所有合法的退役标量标记。
- 同版本读入必须恰好包含全部活动 ID。新读者可读老版本，只要所有现行活动 ID 存在且类型完全一致。只允许丢弃明确保留的退役 ID，并完全校验它的旧载荷；有 `wire` 的退役 ID 必须与其类型标记完全匹配，即使其他标记的载荷长度相同。
- 拒绝未来写者、零版本、缺失必填、未知 ID 或标记、非法尺寸、重复/无序 ID、同版本墓碑、非有限浮点、非法 UTF-8、截断或尾随字节。读入不调用业务初始化、构造或默认值钩子，不修改全局对象。
- 发布新记录写者前，用 Rust `wang_core::record::verify_evolution` 对照前一已发布声明：拒绝降级、复用或丢弃墓碑、删字段不留墓碑、保留 ID 换类型、给新退役 ID 固定错误的旧类型、改变或移除已固定的类型，以及未升版改变 wire 结构（包括把既有无类型墓碑改为有类型）。给较早的无类型墓碑添加类型时，应人工对照最初退役前的发布声明；最近的无类型声明不能证明它以前的类型。保留旧声明作为发布依据；字节本身不能证明不可信发布者的完整历史。新增字段可能使旧数据缺少必填，需由产品显式决定迁移，不能当作此版本自动支持。

### 发布前检查旧存档的声明兼容性

假设上版写者只保存了字段 1 和 3，新读者升版后增加字段 4（等级）。这可以通过发布演进检查，但旧存档没有字段 4，不能直接读入。发布前可用 Rust `wang_core::record::verify_read_compatibility(writer, reader, id)`，或在同一份库里已装载两个版本的 C 宿主中调用：

```c
int32_t status = wang_embed_record_preflight(old_engine, next_engine, "game.room", 9);
```

- 方向是**已发布写者 → 候选读者**。先检查既有的发布演进规则，再按数字 ID 顺序检查新读者的每个必填字段。上例会指出第一个缺少的字段 ID 和名字；即使字段有热更 `@default`，也不补值。改名、重排或按规则退役仍可通过。该检查比试读一份存档更严格，例如丢弃旧墓碑即使不影响某一份数据，也会拒绝。
- 两个引擎都必须存活、空闲、来自同一份库，可为同一个实例。按明确的 UTF-8 字节数传入 schema ID，不计结尾 NUL。空引擎指针或非零长度的空指针返回 `WANG_ERR_NULL`；非法名称、未装载、声明缺失或不兼容返回 `WANG_ERR_INVALID`。声明错误只向读者报告。不要在错误回调里重入，不可传入已销毁的引擎指针。
- 预检不运行 Wang 代码，不读取存档字节，不迁移、注册或修改对象，不切换程序。返回 `WANG_OK` 只代表这对声明兼容，不证明实际字节有效、来源可信或更早版本可读。每个仍要支持的写者版本都应单独检查；实际恢复仍必须调用 `wang_embed_record_import` 并检查返回值。若新增必填导致失败，应明确安排产品迁移，不能跳过读入校验。

## Wire V1

多字节整数全用 little-endian；无 padding。总长至多 1 MiB，字段数至多 1024。schema ID 为 1–128 字节 ASCII 字母、数字、点、下划线或连字符。

| 顺序 | 内容 |
|---|---|
| 1 | `57 4E 47 52 01`（WNGR + wire 版本 1） |
| 2 | `u8` schema ID 字节数，随后该 ID |
| 3 | `u32` 写者 schema 版本，`u16` 活动字段数 |
| 4 | 每项：`u32` 正字段 ID、`u8` 类型标记、`u32` 载荷长度、载荷；ID 严格递增 |

标记 1 = bool（1 字节 0/1）；2–5 = 二补码 int8/16/32/64；6–9 = uint8/16/32/64；10/11 = IEEE 754 float32/float64 位串（保留负零）；12 = UTF-8 字节（允许空串和内嵌 NUL，不写终止符）。同一合规状态重复编码字节一致，不做隐式类型转换。

## C 宿主边界

1. 从当前工程调用 `wang_embed_record_export`。传入确切经检查的模块路径（空表示入口）及已初始化的记录全局名。先用空输出、容量 0 询问所需长度，再提供宿主缓冲；缓冲过小返回 `WANG_ERR_INVALID` 和所需长度，但不会写入部分记录。
2. 宿主自行写文件、同步或加签。没有跨进程日志、原子文件覆盖、包签名或认证承诺。
3. 装载目标工程后调用 `wang_embed_record_import`，显式传预期 schema ID。完整校验后返回新对象的本引擎句柄；失败时不创建句柄、不覆盖输出槽或全局值。
4. 应用层可通过现有 `wang_embed_call` 把句柄交给明确的 Wang 恢复函数，再用 `wang_embed_value_release` 释放宿主引用。记录不会自动恢复对象别名图或一批全局。

无需修改现有 `WangValue`、`WangConfig`、ABI 版本号或 Cranelift 内建指令；这些接口是增量导出。较旧的 ABI v1 动态库可能没有预检符号，使用前需匹配头文件和宿主库，不能只比较 ABI 版本号。

## 复现

```powershell
cargo build --locked --offline -p wang-cli -p wang-embed
pwsh -NoProfile -File ./tests/embed-record-abi.ps1
cargo test --locked --offline -p wang-core --test f4_portable_records
cargo test --locked --offline -p wang-embed --test embed_test failed_record_import_leaves_the_registry_unmodified
```

C 探针进程独立启动、写文件后退出，再由新进程读取。测试固定独立字节预期，覆盖旧→旧、旧→新、新→新、拒绝新→旧、等长退役标记替换在固定类型读者中被拒绝（旧无类型读者仍可读）、拒绝依靠热默认补字段以及失败保持原全局和输出槽；Rust 宿主测试另直接核对失败不登记句柄。
