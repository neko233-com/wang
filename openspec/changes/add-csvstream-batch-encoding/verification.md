# 本机验证：CSV 整表编码

- NEKO233，Windows x64 MSVC。基线 `3e9cecfced8453d49321ce5447df66a11c03d48b`；候选为本变更源码及基线的运行时。仅私有离线 Cargo 目标，无其他工作树或仓库写入。
- 基线和候选分别对同一 `csvstream.encode_rows(parsed.rows, ",")` 正常调用运行 `wang check --json`：基线退出 1，报模块没有该函数；候选退出 0，`wang-check/1` 的 `ok=true`。
- 候选离线 `cargo build --locked --offline -p wang-cli --bin wang`，CLI SHA-256 `ACCA7F3AEF3F18B70CD2DAB7672E7CD30E44BDA4544EB064D3F1630A337C36AC`。基线源码生成的被忽略 native types 对象 SHA-256 `02A0ECDBF5203A09E8CF4817B10FE37DF160CFD8BE6E82E34845FACF0EE7F223`，未提交生成资产。

## 聚焦用例

```powershell
cargo test --locked --offline -p wang-core --test stdlib_policy csvstream_
wang format crates/wang-core/stdlib/csvstream.wang --check
wang format crates/wang-core/stdlib/tests/csvstream.test.wang --check
wang test crates/wang-core/stdlib/tests/csvstream.test.wang --strict -j 2
wang test crates/wang-core/stdlib/tests/csvstream.test.wang --native --strict -j 2
openspec validate add-csvstream-batch-encoding --strict
openspec validate stdlib-csvstream --type spec --strict
```

Rust 策略及配置 2/2 通过，归档仅含入口及 csvstream，模块禁令保持有效。Wang VM 9/9，默认 Cranelift native 9/9（0 失败，0 unsupported）；包含既有 6 项及新增的 3 项。覆盖带前导零、Unicode、逗号、双引号、字段内 CRLF、末尾空字段的不等宽记录，单标量非 ASCII 分隔符，空表与单个空字段，原字段不变，逐字节等于已有单行编码并可往返。Wang 格式和两个严格规格检查通过。

## 实际源程序、归档和 PE

独立源码由同一测试文件的三个 `csv_encode_rows_*` 函数去掉 `@test` 后生成；`main` 调用这三个函数并打印 `csvstream encode_rows: 3 cases`。对正例与下述两个普通配置拒绝例分别运行：

```powershell
wang run CASE.wang
wang build-lib CASE.wang -o CASE.wanglib
wang run CASE.wanglib
wang build-bin CASE.wang -o pe-CASE
& ./pe-CASE/CASE.exe
```

三个正例断言在三个执行入口全部成立，均退出 0 且 stdout 字节一致（ASCII 一行，以 LF 结尾）。源码及 PE 不写 stderr，归档仅有两模块装载提示。正例源 SHA-256 `EAE8D90125FB953136F24BE4743A35A77E020AAE46B119DE72933074606E65F3`、归档 `A3825A4C6C256AB06333FBD0ADDE2DE81CDAB8D3DB5DE6A1264197C00E100721`、PE `FDB49FC46FF97EB514532C603889F2216B086490EA81229FB4E622BE1E826D5C`。三个产物各自检查 PE x64 机器标识、`wang.pack.json` 的 `target=bin-aot` 和有 `retention.pe_runtime`；无 VM 回退。

两个独立拒绝例在三个执行入口均退出 1，stdout 为空，诊断保持同一原因：
1. 空 `List<csvstream.Row>`，调用 `Io.Println(csvstream.encode_rows(rows, ""));`。空表仍拒绝非法分隔符。
2. 解析一行 `"x"`，随后给结果追加 `new csvstream.Row { fields: empty }`（`empty` 为 `List<string>` 空列表），在 `Io.Println` 中编码整表。零字段行拒绝，没有提前输出第一行。

这是局部 Windows 功能证据，非全仓稳定门禁、跨平台验收、性能阈值或发布证据；未改变读取器生命周期和原生实现。
