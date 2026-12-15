# W51 · 普通 JSON 路径的 Windows 局部验收

在 Foshan 的 Windows x64 MSVC 环境中，源码 VM、无源码目录里的 ABI 2 冷包和自链接 PE 都按同一条带 Unicode 空白的路径读写玩家数组。三路都能区分显式 null 和缺失元素，写入不会误把玩家数组替换成对象。

## 实测版本

- **Types 对象**：在 `07eeea15ff2222878f1dd7a05efbd4d88bc1a9b5`（树 `2302de6d7fd9768ddb4e9d4b01e4137a18ed3fc3`，基线 `f63aa02ed9170a35c635d12c20079e2ff2fa4834`）只执行一次 `-TypesOnly`。核对 AMD64、六项原始输入、标记、路径读取和写入符号，沿用未变的 FS、Sync 和 Log 对象。
- **CLI 与用例**：在组合提交 `d9bea6818cabb27ef62ac3f855f42e5d6aae824b`（树 `49fb51f9ba9d4fb44b4f7f4db126d06fe088ad6a`）核对本组 11 个文件及六项原始输入未变后，复用上面的 Types。按[原始验收方案](validation.md)只构建一次默认 CLI，锁定依赖、离线、`-j 2`、关闭 dev/test 调试信息。核对依赖清单、CLI 内四个对象与内置 os 源。编译有 8 条 wang-aot 和 3 条 wang-core 警告。
- **证据边界**：原始方案保留为验收前版本，实际结果以本文为准。下列记录只对应组合提交上的 W51 定向组，不表示测过同批其他变更或重新构建了文档提交。

## 结果

1. [路径组](../../../tests/json_paths.test.wang)在 VM、严格原生各通过 8/8，无跳过或不支持项。原有 5 项外新增 3 项：逐个检查 25 个 White_Space 标量在下标左、右和两侧的行为；检查带加号和前导零的下标、别名写入、补位、删除压缩及独立快照；检查裸键不裁边，U+FEFF、U+200B、NUL、内部空白等无效下标仍跳过该片段。
2. [玩家存档夹具](../../../tests/fixtures/json-path-spaces.wang)使用固定的五行期望值，不拿某一后端作参考。源码 VM、移除暂存源码后以新 Wang home 启动的冷包、直接运行的 AMD64 PE 都退出 0，stdout 均为 210 字节 UTF-8，每行结尾为 LF，逐字节一致。冷目录只有归档，包中恰含原样的入口和 os 两个模块。无插件原生构建的清单标识为 `bin-aot`。
3. 同一组产物各运行 `depth` 和 `growth` 两个拒绝场景，共六次，均退出 1、stdout 为空。129 个有效段报 `json set path too deep`；空数组写下标 1048576 报 `json set array growth limit exceeded`。源码和冷包分别定位到入口 38:9、40:9，并有 main 调用说明；PE 为 `wang:` 加错误文案，不声称三路堆栈一致。
4. 两份 Wang 文件的只读格式检查和 `align-json-path-index-trim`、`stdlib-serialization` 两项严格规范检查均通过。门禁合计 19 个限时 Job，均在执行前登记，确认根进程退出、两条输出流结束、活动进程数最终为零。17 个自然归零；Types 和 Cargo 各有一个自有 vctip 辅助进程，等待后只清理相应 Job。

## 实测 SHA-256

| 项目 | SHA-256 |
|---|---|
| 原始 validation.md | `9D206BCC86DA89C73CD8F212BF5859F919FB8D61A46BD719815CF4264A8BF12B` |
| 路径组 | `1582EC7FEC879D10FDCC88417361C4BF3324B629CD0DCB0AB6391D74C1DD62E5` |
| 存档夹具 | `D8CDCE9EB938A603581301809624579FAB3AC742C741C0C9BF76C27E68A646A5` |
| runtime_types.c 原始工作树字节 | `6A3CD12BA4EC491649FBDFA0FDCF52506392B953C6DA45BAABD15B0D6AF0ACC1` |
| Types 六源标记摘要 | `8c7b7018016c51daf186f6217fdf73043e7567270f3ff2fb33d5e1ff519d6f52` |
| Types COFF | `E4209285A16FEF0E43E324E9033B27E4EF38F4399CDFEA88059DA35527F06147` |
| CLI | `94B335030748D9B485D21996D28A8DC64F3CF89C80B7C9E2FC91E0DCEDCEEBAF` |
| CLI 依赖清单 | `AFA37376A467DEADB9440C89214A68982414ED083A399A8910E5849291AECB22` |
| ABI 2 归档（4369 字节） | `70967810750C2B1A5A092B4973A61536520F6A4656F052A59994A9F3720031A7` |
| 自链接 PE（38400 字节） | `1F7C5EE439805ACFF503475D615400D246BDB8718BCA596AF2CF69FD3F4D576B` |
| 原生包清单 | `BA7A6DB0C9E6032FDE6F0D0E218351EA1443E85BB4858E1A80427EF043F0788F` |
| 固定输出与三路 stdout | `9308C0979AE6B2D7338C2A849E755AFE4983B0796CF657574D5FFB3CAD7FB01D` |
| 本机验收脚本 | `52A38CD2881CBA78D9B8B7E8BE37086B7FFA74D89F0D912F616786B8067189C5` |
| 本机 types.sha256（12 项） | `C71C44EE650F1FD8C11E733245B11D69B95237833C92AFC99C1B8E23E8B7D2C1` |
| 本机 buildidentity.txt | `DEDDBE7805E044EF1A27259938924B8B7AAA9D06407157E8064C210A256146F1` |
| 本机 cargo.err | `29FA27ED8E2119A37B9EC725F37A3850BC38A05FF61DE5E79A25638D30652621` |
| 本机 fixture.artifacts | `05752DB08614150CBE64476BAB7D9A63D01627457A519E2F02D1A8B20D756156` |
| 本机 summary.txt | `D75212E8EA2B2E01C57026BECD103D811427AD1A42C745B9F33A6B8167B50A78` |

范围限于普通 JSON 的方括号下标。进程拒绝不能直接观测错误后的树或分配量；未验证全部路径语法、一般数值转换、Json.Order、全仓或其他平台。
