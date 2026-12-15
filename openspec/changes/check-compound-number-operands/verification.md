# Windows x64 数值复合赋值验收

2026-12-15，Windows x64 MSVC。实际验收提交 `8fc73f79a7cdc18a91dc24301726f83a591771c1`，树 `b1522abae6edd597ec4be1f9a99d36ab7e9a26f5`，父 `06f4bbbf3e470097ffa8863e08485cfdb2097c44`。以下记录晚于实测，未改代码、语料或规范。

## 范围与结果

```text
cargo test --locked --offline -j 2 -p wang-cli --test compound_numbers --message-format=json-render-diagnostics -- --nocapture --test-threads=1
openspec validate check-compound-number-operands --strict --no-interactive
openspec validate type-system-generics --type spec --strict --no-interactive
```

使用独立空目标目录和 TEMP/TMP、dev/test debug=0，未设置 Wang 覆盖变量。仅一次 Cargo，`compound_operands_checked_before_lowering_and_wrapped_only_on_store` 通过（1/1，0 忽略、0 过滤，测试本身 1.19 秒）。既有 core 3、AOT 9 个编译警告保留，不主张零警告。两项 strict 均通过，标准错误为空。

- 五个负例文件分别仅调用 `wang check main.wang --json`，退出 1，应用标准错误为空。46 个位置的诊断文案与半开字节范围匹配：每个运算符六种跨族或跨符号方向、对 uint8 的 -1 和 256、对 int32 的 0.5，另含一次普通赋值 int32 到 int8 的收窄拒绝。未对这些输入求值或生成原生程序。
- 正例 `crates/wang-cli/tests/support/compound_numbers.wang` 走源 VM、删除外部源码后仅有一个 ABI 2 归档的冷目录 VM、默认自链接 AMD64 PE。另核归档内唯一文件身份和源内容，及默认 `--no-plugins` 构建的 bin-aot 保留信息与 PE 头。每路退出 0、应用标准错误为空；标准输出分别逐字节符合固定的 17 行、108 字节预期，并非将其中一路当金值。
- 其中 uint8 的 255 除以 uint16 的 256 为 0，取余为 255；对 float32 的 -16777216，加裸字面量 16777217 为正零，加真实 float64 的同一值为 1。另核上下文浮点字面量与整数、负零、次正规舍入、NaN 转位、带符号最小值、uint64 最大字面量、一次有输出的宽右值字段更新、显式转换和字符串追加。

## 本次实物的 SHA-256

| 实物 | 摘要 |
| --- | --- |
| Wang 语料 | `EAAEA10DCE547D2BFAD462ADD444DDC7B99CB47B6FE4D7C6A8A6553F7F32C039` |
| 三路各自的标准输出 | `206BB2E4A635965AE88D6D3499D2AF94BED71B17A7F0172190C39C9E28CD483E` |
| ABI 2 归档 | `53E17A7191EDA21DBF90C457D05C980021F35D8D4850558D432D06E29F677370` |
| 应用 PE | `DDF0661B23FEFCC64B9FB8F2EE2121E1FA85B254B3E456BE039AF0BB5A49CE06` |
| wang.exe | `C1187151C6FB7B8AFC830B1BA7DBED175C4210D7546FD26E39D355C152C8B384` |
| compound_numbers-9d6b074592227294.exe | `F7A1B580EAEE8094F19C3EEEE3DA1F2E99BFCB81BFC518F62A81DDDA7BBF06AA` |
| Types COFF | `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56` |
| FS COFF | `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183` |
| Sync COFF | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` |
| Log COFF | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |

未重编运行时。六个原始输入与 `wang_types_input_v1_98a4f1389098bc3d3ab84f0f8208add14ac07cb204690ff2f97cca201bfa4e98` 对应。按 Cargo 的两个非复用 compiler-artifact 解析实际路径，另核 CLI 的构建副本与实际运行文件相同，以及测试依赖清单中的 Wang 语料和 CARGO_BIN_EXE_wang。

## 进程与边界

Cargo 和两个 strict 各用启动前已登记的独立 Windows Job，时限分别 720、30、30 秒。均双流 EOF、清理前与最终 Active=0，无需强制终止。组内十次调用（五次检查、两次构建、三次应用运行）各用独立 20 秒 Job，命令状态与 capture.issues 逐次断言；空 issues 需要正常回收、双流关闭和活动进程清零。未另记每个组内 PID。临时目录结束时为空。

仅此 Windows 标量语料和对应检查器边界。未验证其他平台、Hosted、所有位置与表达式组合、移位、向量、融合乘加或一般性归约。不能据此关闭整个数值契约。
