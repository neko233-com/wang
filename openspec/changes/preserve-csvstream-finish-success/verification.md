# Windows 本机验证：CSV 成功结束不被晚到输入覆盖

NEKO233 Windows x64 MSVC、离线、私有工作树；基线 `7aa3257fb13fed1720edc92c64edcc51a4369b68`，CLI SHA-256 `C18281E3E0DCB747CC51701104E4606F88C3A590108F409820228A452BAC5353`；候选 CLI `AEDA942B922DE5E18DB89BF309CFBDD516E489A4CD51CCF73A6C0DEA5460608A`。两者使用同一基线源码生成的本机忽略对象 `6B1730D72D52D842EC213893948CB0187D0F0F8473D43657B0262822CAA52F6D`，无已提交运行时变更。

## 聚焦回归

```powershell
cargo build --locked --offline -p wang-cli --bin wang
wang format crates/wang-core/stdlib/csvstream.wang --check
wang format crates/wang-core/stdlib/tests/csvstream.test.wang --check
wang test crates/wang-core/stdlib/tests/csvstream.test.wang --strict -j 2
wang test crates/wang-core/stdlib/tests/csvstream.test.wang --native --strict -j 2
openspec validate preserve-csvstream-finish-success --strict
openspec validate stdlib-csvstream --type spec --strict
```

按相同的十项用例，基线 VM 9 通过，只有新增的 `csv_late_feed_does_not_replace_successful_finish` 在晚到记录后的 `Assert(batch.ok)` 失败；候选 VM 10/10，原生 10/10（无 unsupported）。解析语法错误仍粘性、未闭引号在 EOF 仍粘性、`record_too_long` 在反复 `feed` / `finish` 不变。Wang 格式及范围内两项严格规格检查通过。

## 同一独立源码的三个实际入口

用与用例相同的普通数据（`0001,Scout\r\n0002,"Village, east"`），成功结束且提交一次无行尾的末行，再输入有效的 `0003,Archivist\r\n` 与空块，检查原行不变及 `finished` 的位置（3,1）；另外用独立的空解析器先成功结束，再用空块作为**首次**晚到调用，位置（1,1）。加上有未闭引号的普通末行、引号后误加普通文本、以及 `framing.decoder("le", 16)` 的正常关闭和晚到帧作为独立控制。重复成功 `finish()` 得到 `ok=true`、`code=""`、位置 (0,0) 与空批；旧执行的区别仅在两个晚到后的 CSV `finish()` 返回 `finished` 而非成功。

```powershell
wang run csv-lifecycle-paired.wang
wang build-lib csv-lifecycle-paired.wang -o csv-lifecycle-paired.wanglib
wang run csv-lifecycle-paired.wanglib
wang build-bin csv-lifecycle-paired.wang -o pe
& ./pe/csv-lifecycle-paired.exe
```

对应源码 SHA-256 `5A20FE2E1D4D09DF2D6BB8E2D29377F3588847041DA987A7235651C01AC05117`。每个版本三个入口分别均退出 0，单版本三者 stdout 完全一致；只有归档输出正常装载提示。基线 PE SHA-256 `0903AD06769734253B986DA211D017988824359B806B880344449CE39FCA1123`，候选 `E5EF4ACEEFDE4E05C93CC45BA9C10F38F33691EFF0D2D315AE40EE5C4A8542BD`；分别实读 PE 的 x64 标识，确认 `target=bin-aot` 和 `retention.pe_runtime`，实际运行无解释器回退。

只验证受影响的 Windows 目标；未跑全仓或跨平台门禁，未改变 framing、CSV 编码、权限或任何公开布局。
