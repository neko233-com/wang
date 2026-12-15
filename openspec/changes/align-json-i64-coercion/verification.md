# W49 · 普通 JSON 整数转换的 Windows 局部记录

Foshan，2026-12-15，Windows x64 MSVC。实测源码 `b9456c7136172dece00e51e697a650cb8585b0a3`（基于 `a63cdba4c2fbe05f5dd956db4d8fee161bfa4fe0`）。执行[本组门禁](validation.md)时只重建一次私有 Types，再锁定离线依赖，以两个编译任务、默认选项和 debug 信息关闭的 dev 配置构建一次 CLI。其依赖清单、四个嵌入运行时对象和内置 os 源均已核对。FS、Sync、Log 与基线相同；原 Types 标记后缀 `e9237c1b…` 已由下表的六源摘要替代。没有使用旧可执行文件作失败对照。后续 [W50](../verify-baseenc-windows-corpus/verification.md) 只添加独立输入和规格，复用该 CLI，不把两组结果记成对交付文档的再次构建。

## 实测

- [标量组](../../../tests/json_scalar_kinds.test.wang)：源码 VM 4/4，无跳过；严格原生 4/4，无不支持项。两种入口各只求值一次，读取不改字符串或共享根；已有标量标签与 int64 边界仍通过。
- [独立夹具](../../../tests/fixtures/json-as-i64.wang)：源码 VM、移除暂存源码后的 ABI 2 冷包（入口与 os 两模块）和直接运行的 Win64 自链接 PE，各与独立固定的 12 行双列整数逐字节相同，均为 268 字节 LF，退出 0。含正负号、Unicode 边界空白、两端点、超过 2^53 的 ID、有限 ±12.75 两个截断对照；原有 `Json.Order` 数字读取 31 的断言在三路均通过。生成的应用对象可见普通 checked 和原始 raw 两个符号。
- `abc`、`nul`、`overflow`、`bool`、`object` 各三路；另有 `suffix`、`sign`、`missing`、`array` **仅源码 VM**。共 19 次拒绝均为退出 1、stdout 空、stderr 含规定的普通语言诊断；NUL 后的字符未丢失。后一组未验冷包及 PE。
- 两个 Wang 文件的只读格式检查和 `align-json-i64-coercion`、`stdlib-serialization` 两个严格规范检查均通过。32 个限时 Job 均先登记后执行；31 个自然归零，只有 Types 编译的一个自有 vctip 辅助进程由该 Job 收口。全部确认根进程退出且活动进程数为零。离线编译有警告，不代表零警告。

## 可复核的 SHA-256

| 项目 | SHA-256 |
|---|---|
| 测试入口 | `88DEC99693D52ADF7D54BAD5DF5567B7D0182747F98CDDDFB408EAD9B3434312` |
| CLI | `A48C11A306855821C7FCE1F7A3C6036DA0235A8364F0D5160599775C4376833D` |
| CLI 依赖清单 | `1DA391E39D27043294EF0441A64DC8FAF3248B300B4444A63E10D30C3E590CB2` |
| Types 六源原字节标记摘要 | `80dcb0df87200dab8ba47d88657a102dcb764c98fe9064ef4e1df6b9ae7055d5` |
| Types COFF | `720EF87895EDBDDD3F2E894E3BC7BE85F8D6D2B91E3B98AB3B190BC51AC7580E` |
| ABI 2 冷包 | `BF90FF52BD588228156D718F57D9578DAEA2909E6EBA1AD710C48DAC68267232` |
| 自链接 PE | `CB3E2BC5EC1DB11876F0306966905DA7352F9C5A9DEA16EF43D941DFF6194F23` |
| 原生包清单 | `D5CBB1CE8828ED45184EA8240F19C5D9EF69AAB9942471DFE380F10AEF545996` |
| 固定输出与三路 stdout | `3F657F315006D1F9876F07260B837B8990DCCF1E93D7C20423749A2F2E594D9E` |
| 本机 `summary.txt` | `696DDCEEDCF2C31B405B1C9C4F0DE8AC054018B5B748E49AFD80A641E2F99C00` |
| 本机 215 项收据索引 | `096F4C42BF34A6DC4370016A2229EA0475E0EFC146BC52356393B0F1F62C08C3` |

范围只到普通整数转换。未验非有限或界外浮点、一般浮点文本、JSON 解析器全域、其他 getter、有序模型完整语义、任务失败、模组策略或其他平台。
