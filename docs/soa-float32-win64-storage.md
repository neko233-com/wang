# Float32Column：Win64 原生列存储实测

本机 Windows x64 MSVC，源码 `7cbb72ef8ad8a81df039b7f2971366a73907e8fb`，树 `593be4f82d45745bb613d18bae3449a0a7a8e57b`。用[同一份 Wang 程序](../crates/wang-core/tests/support/float32_column_storage.wang.txt)生成一份无插件代码对象，分别自链接两个 PE。普通 PE 用原有四件运行时执行 Wang 的百万行入口，退出 0、无输出；**实际分配数字来自测试专用观测 PE**，不是普通 PE 上报的指标。

## 计量边界

[受限链接测试](../crates/wang-aot/src/linker/mod.rs)核实 `make`、`write_samples`、`read_samples` 的 Wang 类型、降低后的签名和 COFF 符号归属，要求没有需初始化的全局变量。观测 PE 调用这三个相同的函数，类身份与编译器输出均为 `3344441143848565440`。[私有包装器](../crates/wang-aot/tests/fixtures/private_float32_column_runtime.c)直接包含该版 FS 源码，每次 Types 分配原样委托真实分配器一次，未替换正式运行时资产，也没有新增公开接口。

| 实测（字节，除非另注） | 5 行 | 1,000,000 行 |
| --- | ---: | ---: |
| 数据长度、可用容量（两者相同） | 20 | 4,000,000 |
| 数据请求（仅此块另有 1 个零终止字节） | 21 | 4,000,001 |
| 最大单块请求 | 24 | 4,000,001 |
| 数据块实际取整后的大小，不含块头 | 32 | 4,000,016 |
| 对象 / 字段槽 / 字节描述符请求 | 24 / 16 / 24 | 24 / 16 / 24 |
| 三个固定块取整后合计 | 96 | 96 |
| 四个分配头（每个 24） | 96 | 96 |
| 四块总耗用，含取整与头 | 224 | 4,000,208 |
| 独立列出：该次扩区的 Win32 VirtualAlloc 请求 | 65,536 | 4,194,304 |
| 数据地址模 16 | 0 | 8 |

每次构造恰好 4 次新分配。按实际对象指针依次匹配字段、描述符和数据指针，先核实每块的新分配区间和请求大小，再读其内容。构造期 FS 全局分配次数须与这四次一致；任何未归属的额外分配、复用或释放均拒绝计入。两列初始全零，首、中、末行写入 `1.5`、`-12.5`、`-0.0` 后逐行核对四字节小端表示及未触及的行。每列这三次写和三次读各新增 0 次 FS 分配，指针不变。扩区后又核对小列仍存活。

百万行数据本身没有逐行装箱。终止字节和取整空间都不是容量；扩区请求包含块所在空间，**不可再与块总耗用相加**。未测系统物理驻留、运行时其他路径、回收性能或通用 `List<float32>`，不保证 SIMD 的 16 字节对齐。

## 仅按需复核

在独立签出和全新 Cargo 目标下准备匹配的 FS、Types、Sync、Log，清除 Wang 运行覆盖，开发/测试调试信息设为 0。先建空目录 `build/column-storage`。以链接测试所列十个相对路径顺序计算 `$marker`：每个路径（UTF-8，正斜线）和原始文件内容分别加小端 u64 字节长度前缀，依次送入 SHA-256，给小写摘要加前缀 `wang_column_source_v1_`。换行变化也须重算；Types 使用现有独立六输入标记。以下五个进程分别放入启动前纳管的限时 Job，核对退出和双流 EOF 后才继续，不用跨进程统计差值。

```powershell
cl /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING "/DWANG_COLUMN_SOURCE_MARKER=$marker" /c /Fobuild\column-storage\column.obj crates\wang-aot\tests\fixtures\private_float32_column_runtime.c
ml64 /nologo /c /Fobuild\column-storage\chkstk.obj crates\wang-aot\src\chkstk.asm
# 仅为下一条设置 WANG_TEST_COLUMN_PINS：上两件及 FS、Types、Sync、Log 六个已核 SHA-256，用冒号连接。
cargo test --locked --offline -j2 -p wang-aot --lib --message-format=json-render-diagnostics -- linker::selflink_test::self_link_private_float32_column_probe --exact --ignored --test-threads=1 --nocapture
# 清除 WANG_TEST_COLUMN_PINS，核对刚产出的两份 PE 与链接测试记录，再分别运行。
.\build\column-storage\products\ordinary.exe
.\build\column-storage\products\observed.exe
```

第 1 项 CL 退出 0、双 EOF，90 秒后仅有其 Job 内已确认的 `vctip` 辅助进程，由守卫清理至 0，**非自然归零**。首轮外层因此返回 1。复核原始回执与原对象后，仅继续第 2–5 项，没有重编第 1 项；均退出 0、双 EOF、自然归零。链接单测 1 通过、87 过滤，两份 PE 分开核验。下列 SHA-256 对应本次本地回执，不提交产物：

| 项 | SHA-256 |
| --- | --- |
| 第 1 项结果 / 清理 | `BA00F61F498715BFF79086507A9C937FC35874ABEBEEEE0975AD1C6B950FCF0F` / `2F648AB58A65CA37E28EEB6A2AA37511E85E2617937E9518A88AE9C1741A1C44` |
| 包装器原始输入标记的摘要 | `e3be57bc6e853bac2ae8ded8addbe1090c5fea3d9e90de8315cbd13c5c4f7211` |
| 包装器 / 栈探针对象 | `0E2458A86B3DC081FAB1A433FF5F1B4BAA7153E8BD89E609FF15712FDF92140C` / `47CBD0340D15140D56E38F7461CBAD3EDCE99FA2050CFFC98CBC8B5280500273` |
| 正式 FS / Types | `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183` / `BC3581C61A49BEB5E027EC2A8F64155B7A9C465377DEB40617A86959C1AC972E` |
| 正式 Sync / Log | `EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942` / `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| 共享 Wang 代码对象 | `CCFBFA14A94B2FD740B5D65C5330CAB17F35E1B8CDBA5A2D6FC172292376EDFB` |
| 普通 PE | `7619732F31D872D93C8B3939A9AAF4068FAE32240D0EE7EDB916AA83953856BE` |
| 观测 PE | `378171FB708B502A0C3014E70A1ABD6BEF6A7E813C2C42714C7D0C4036E17A7B` |
| 观测标准输出（两行 LF） | `A1E42675F5348DABC5F3BD408E66605135D3E2669848B12F05B8DE7B93E13454` |
| 续门 44 项索引，含首轮回执引用及六件身份 | `AC1243D54AE4DFA50FFB86BE21F7548A3D092781BBAD4BB51CED4EA5346377D5` |
