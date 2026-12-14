# Windows x64 数值极值：定向证据

2026-12-15，Foshan。实测源码 `930b34f9bca7aa6049842407ed47ed4b3e4687f3`，树 `b5f75045c94c2dd3fac473c77ff80bc269d9eff5`，父提交 `49e770beaeece39bd4354d1114af33b3aa7b9c9b`。以下二进制和执行结果只对应此源码；后续叠加独立记录迁移改动的提交不据此声称已经重新编译整树。

## 一次局部组

开发和测试的调试信息等级均为 0。未开启实验路径或 `WANG_AOT_CC`。只重建 Windows types 对象；Cargo 启动时没有其它 Cargo 根。未运行旧程序对照。

```powershell
pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly
cargo test --locked --offline -j 2 -p wang-cli --test math_extrema -- --nocapture --test-threads=1
openspec validate align-binary64-extrema --strict
openspec validate language-core --type spec --strict
```

[定向测试](../../../crates/wang-cli/tests/math_extrema.rs) 通过 1/1（1.10 秒）。[Wang 入口](../../../crates/wang-cli/tests/support/math_extrema.wang) 只构建一次归档和一次原生程序：

1. `run main.wang` 运行源码 VM。
2. `build-lib main.wang -o extrema.wanglib`，再由 `build main.wang --no-plugins -o native` 生成普通自链接产品。验证 `bin-aot`、`retention.pe_runtime` 和真实 AMD64 PE 文件头。
3. 将归档单独复制到空目录，移除临时源码。以新目录和独立的新 Wang home 加载 `run extrema.wanglib`，核对安装提示并运行入口。使用默认 ABI 2，依据是同版 [wanglib 写入和解码检查](../../../crates/wang-core/src/wanglib.rs) 及实际装载成功，不是另一个 ABI 开关。这里的冷包指外部源文件缺席，不表示包内没有 Wang 源码。
4. 直接执行同一批生成的自链接 PE。

## 位模式核对

输入为 16 种原始表示，包含双符号的零、最小和最大次正规值、最小正规值、最大有限值、无穷，另有 12、-3 和两种 NaN 拼写。两种 NaN 在 `Math.Float64FromBits` 边界已规范化，不是两种原始载荷的传递实验。按有序输入对遍历 16×16，每对分别输出最小值和最大值的 uint64 位表示。

Rust 参考不调用浮点数学函数。它按整数幅度识别 NaN，其余输入负数逐位取反、非负数置符号位，再以无符号键排序。四样本折叠的端点直接给定，独立于该排序：

| 依次输入 | 最小值，最大值 | 对应两行 uint64 |
|---|---|---|
| NaN、12、-3、NaN | -3，12 | `13837309855095848960`，`4622945017495814144` |
| NaN、+0、-0、NaN | -0，+0 | `9223372036854775808`，`0` |

三个入口各返回 516 行、8,899 字节，均逐行匹配整数参考，包含末尾 LF，无多余行。另用固定顺序表独立核对全部输出摘要。三份 stdout 的 SHA-256 均为 `45620C80DB8128D8C64EAD9EDFFDDE77EFFCD654B02A2C3DF3D17A824893D0C4`。

## 进程与校验

- 源码、打包、构建、冷装载和 PE 五个内部 Job 均在镜像执行前入组，每个上限 20 秒，退出码为 0，监督器无问题且活动数归零。
- **两次外层构建监督的自然清空检查失败**。Types（PID 44464，上限 75 秒）和 Cargo（PID 89204，上限 300 秒）均返回 0；先保存 stdout、stderr 和退出码，再等待 3 秒，两个私有 Job 各有一个已核归属的 MSVC `vctip`（分别为 123028 和 62744）。分别只清退自有 Job，确认根退出且活动数为 0。未重复编译或执行已通过组。
- 首次变更严格校验（93620）因需求段落超过 500 字符退出 1。仅缩短增量和主规范的同一段，保留场景与语义；变更与 `language-core` 严格校验（131212、130692）均返回 0。三个规范 Job 均自然归零。

## 实测身份

测试程序的 `.d` 确认了实际使用的 CLI 路径，依赖侧镜像与 CLI 哈希相同；没有独立二次构建。按清单六个文件名与原始字节的 u64 小端长度前缀重算，编译前后、COFF 符号与 CLI 内嵌标记均为 `wang_types_input_v1_9d1842f8114fd4c16200d8352ffd45f9bc49f35a6c18ab8055c2ed2cbaf74a93`。

| 产物 | SHA-256 |
|---|---|
| CLI | `55A3AD1B4FF9298203A41BB9D7C287F8DB78062801DAB2A82A3B53A26A52328B` |
| 自链接 PE | `895B08807D17BDF9CD1FEE35DC14026354675621FF8BDFE3100C636DD1E67288` |
| 冷装载归档 | `06B8CF64729CC5C73A9989ABD2278180EAC163D23B5753816855BDC755C4C1C1` |
| 集成测试程序 | `700FCC9121C88DC23BAF80996195D168124A85827A6F322859B7B9A10BEF0F8A` |
| types COFF（341,053 字节） | `F87333911FB7DD043792C7B1757775B22DCE1CCDA62D78AFDC3ACA0241DEE838` |
| FS COFF（不变） | `F3D59F2D4D0A6275D6109FEE8AB6451D24BE0F197E09AE9FD5F7A8EEF9A27DF6` |
| sync COFF（不变） | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` |
| log COFF（不变） | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| 外部 Job 监督辅助程序 | `154359B928D43E3E02D8182747C8898E5D12F98F7DE32C84689DC01AED27EBEF` |
| 仓内 `windows_job.rs` | `D65B8D2D8963711BF8979FEB0FADBC42F91DFD1EE25FD0D627951E31F407449A` |

只覆盖 VM 及 Windows x64 自链接标量 `Math.Min/Max`。有序比较遇 NaN 的既有诊断未改。本组不验证其他本机后端、NaN 原始符号及载荷、自定义浮点环境、SIMD、FMA 或通用确定性。未做整仓或发行验收。
