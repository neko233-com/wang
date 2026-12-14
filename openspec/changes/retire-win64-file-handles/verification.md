# Windows x64 顺序文件句柄：局部验收

2026-12-15，Foshan。源码 `a829a97814167f0c2a8d36a01f0d499f2653da67`，直接基于 `a99fb29f2b174964c8aef2b7186a3efd64428982`。本收据与计划更新不改运行时代码、用例或规范。没有运行旧版程序。

## 范围和命令

在独立工作树中使用原有 FS、sync、log 对象，仅重建 types。使用默认生产路径，未设实验开关或 `WANG_AOT_CC`。开发和测试配置的调试信息等级均为 0，Cargo 离线、两个作业。每条命令在独立限时 Windows Job 中执行，先加入 Job，再继续进程。

```powershell
pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly
cargo test --locked --offline -j 2 -p wang-cli --test win64_fs_handles -- --nocapture --test-threads=1
openspec validate retire-win64-file-handles --strict
openspec validate stdlib-fs --type spec --strict
```

[局部测试](../../../crates/wang-cli/tests/win64_fs_handles.rs) 使用[同一份 Wang 源码](../../../crates/wang-cli/tests/support/win64_fs_handles.wang)。在自有临时目录运行源码 VM；`build main.wang --no-plugins -o native` 构建一次。核对包的 `bin-aot`、`retention.pe_runtime` 和 x86-64 PE 文件头。随后使用同一自链接 PE，分别在两个新目录运行常规组和容量组。

- **VM 和 PE 常规组**：别名共享同一游标；另一个读流有独立进度。关闭后重新打开，再通过旧别名重复关闭，新读流仍可读。旧标识和锁的读写与定位、方向不符的读写（含空写）返回预期 `InvalidPath`、消息、空路径和空值。验证有效写、追加、定位、EOF，以及顺序 130 次打开、关闭和已发标识互异。Rust 另查输入仍为 `0123456789`，截断写后追加得到 `abcd`，新锁文件为空。
- **仅 PE 容量组**：63 个读流和 1 个锁占满；用流关闭锁、用解锁释放读流都不能腾出槽。对有效路径继续打开覆写、追加、锁和读流均得到 `IoError`。正确解锁后读取缺失文件得到 `NotFound`，随即创建写流成功；再用旧锁解锁不能影响它。63 个读流仍分别从 `01` 读起。Rust 独立核对 `preserve.bin` 仍为 `keep`、`recovered.bin` 是 `ok`、原输入与空锁文件不变，`absent.bin`、`absent.lock` 和 `missing.bin` 均不存在。

## 执行与收尾

Cargo 返回 0，`sequential_handles_are_typed_and_retired_before_slot_reuse` 通过（1/1，1.06 秒）。VM、构建、两次 PE 共四个内部 Job 各限 20 秒；四次均返回 0，输出已读完，无监督错误，活动成员归零。三个运行样本的 stderr 均为空。以下 stdout 均以一个 LF 结尾：

| 样本 | 内容 | 字节 | SHA-256 |
|---|---|---:|---|
| VM 和 PE 各一份 | `file handles: streams locks and 130 opens ok` | 45 | `0A619AE7E56100BCBCAE9DD7BC6B150940717CF7529B8615F080880DCDD33400` |
| PE 容量 | `file handles: 64 slots and retry ok` | 36 | `E6A2FBCE30774E4458562707BB63704967E9E09D2B7D645D3C4F617244ED7389` |

**两次外层构建监督的自然清空检查失败。** types 构建（PID 64772，75 秒上限）和 Cargo（PID 97240，300 秒上限）都退出 0，stdout、stderr、退出码在检查清空前保存。3 秒宽限后，各自的私有 Job 仍有一个已核对归属的 MSVC `vctip` 成员（分别是 82932 和 62516）。只停止相应 Job，确认根进程退出且活动数均归零。未重复构建或运行已通过的用例。两个严格规范校验分别退出 0（PID 62864 和 70008），自然归零。

## 产物身份

从 `windows_types.inputs` 的六个文件名和实际文件字节，按每段长度前缀为小端 u64 独立重算标记；构建前后、COFF 符号和 CLI 内嵌标记相同：`wang_types_input_v1_6d83551c49778859582f069396ace21c3d88594e273e9bc1f3e35a04af4d8350`。从本次测试的 `.d` 核对 CLI 路径，依赖输出与 CLI 哈希一致，未另行构建。

| 文件 | SHA-256 |
|---|---|
| types COFF（340714 字节） | `90A53FD8D8E4C515F58FC0D80499487026ABC4CACF87D8BFE299A212DD1B4DB9` |
| FS COFF（不变） | `F3D59F2D4D0A6275D6109FEE8AB6451D24BE0F197E09AE9FD5F7A8EEF9A27DF6` |
| sync COFF（不变） | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` |
| log COFF（不变） | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| CLI | `E77E42CCAD316CF0FE04898DFF8CBC7B263631BA899B0E78279F2022B05B6753` |
| 集成测试程序 | `02B1BAA7A3F87C47DF4A71E8A950637BF1A24EF9A932B2C3051996A95C1C0E7B` |
| Wang 自链接 PE | `3F410EFA892A30241285FD8E55AF761043E81EF11E73A4B41E1E1CB26E20A55B` |
| 外层 Job 监督辅助程序 | `154359B928D43E3E02D8182747C8898E5D12F98F7DE32C84689DC01AED27EBEF` |
| 仓内 `windows_job.rs` | `D65B8D2D8963711BF8979FEB0FADBC42F91DFD1EE25FD0D627951E31F407449A` |

## 边界

只验证顺序访问及满槽时拒绝打开的副作用边界，不保证系统调用失败、磁盘写满或中途退出都能回滚。正 int64 标识耗尽前的保护只经源码审查，没有跑至上界。未实现并发访问、Win64 同路径重复锁检测或系统级互斥；没有改变路径或权限策略。未验证其他平台、整仓或发布门禁。
